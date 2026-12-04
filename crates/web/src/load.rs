//! What the engine measures of its own load, as the owner's page has it: the requests the pages make, counted for each
//! route as they are answered ([`Requests`]), and what was measured over a span, day by day and route by route, from
//! the samples the loop keeps ([`Load`]).
//!
//! A request is counted by the route of the router's table it matched, not by the address asked for, so that
//! `/api/v1/works/3` and `/api/v1/works/4` are one line. It is timed from the moment the engine takes it to the moment an
//! answer is given, which includes what it waits for in the loop's queue; a stream is timed to the head of its answer.
//! A request that is given up before an answer, as one whose handler failed or whose page closed the connection, is
//! counted apart, and a request for a file of the page is not counted. What the page itself spends in reading and
//! drawing is not measured here.
//!
//! Once for each stretch the sampler takes what was counted ([`Requests::take`]) and says it to the loop, which keeps
//! it with the processor the engine used and how long the loop was busy ([`service::sampling`]).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::extract::{MatchedPath, Request, State};
use axum::middleware::{self, Next};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use crate::system::Occupancy;

/// What was counted of one route since it was last taken.
#[derive(Clone, Copy, Debug, Default)]
struct Tally {
    requests: u64,
    failures: u64,
    aborted: u64,
    total_ms: u64,
    max_ms: u64,
}

/// The requests the pages made, counted for each route (method and route) until they are taken.
#[derive(Clone, Debug, Default)]
pub struct Requests {
    tallies: Arc<Mutex<BTreeMap<(String, String), Tally>>>,
}

impl Requests {
    /// Counts through this tally of one route.
    fn count(&self, method: &str, route: &str, count: impl FnOnce(&mut Tally)) {
        // default: a counter another thread was counting in when it failed holds numbers that are still counts.
        let mut tallies = self.tallies.lock().unwrap_or_else(PoisonError::into_inner);
        count(tallies.entry((method.to_string(), route.to_string())).or_default());
    }

    /// What was counted since it was last taken, in the order of the methods and routes, and starts the count over. A
    /// route nobody asked of in that time is not in it.
    pub fn take(&self) -> Vec<store::RouteSample> {
        // default: as in `count`.
        let mut tallies = self.tallies.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *tallies)
            .into_iter()
            .map(|((method, route), tally)| store::RouteSample {
                method,
                route,
                requests: tally.requests,
                failures: tally.failures,
                aborted: tally.aborted,
                total_ms: tally.total_ms,
                max_ms: tally.max_ms,
            })
            .collect()
    }
}

/// Counts each request of the interface that passes through `router` by the route it matched, as `requests` says.
pub fn counting(router: Router, requests: Requests) -> Router {
    router.layer(middleware::from_fn_with_state(requests, count))
}

/// A request that has not been answered: where it is dropped so, it is counted as given up.
struct Pending<'a> {
    requests: &'a Requests,
    method: String,
    route: String,
    answered: bool,
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        if !self.answered {
            self.requests
                .count(&self.method, &self.route, |tally| tally.aborted += 1);
        }
    }
}

async fn count(State(requests): State<Requests>, request: Request, next: Next) -> Response {
    let Some(route) = request
        .extensions()
        .get::<MatchedPath>()
        .map(|path| path.as_str().to_string())
    else {
        return next.run(request).await;
    };
    let method = request.method().as_str().to_string();
    let began = Instant::now();
    let mut pending = Pending {
        requests: &requests,
        method,
        route,
        answered: false,
    };
    let response = next.run(request).await;
    pending.answered = true;
    // default: a request that took more milliseconds than a count holds is counted as the most it holds.
    let took = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
    let failed = response.status().is_server_error();
    requests.count(&pending.method, &pending.route, |tally| {
        tally.requests += 1;
        tally.failures += u64::from(failed);
        tally.total_ms = tally.total_ms.saturating_add(took);
        tally.max_ms = tally.max_ms.max(took);
    });
    response
}

/// Measures the engine's own load on `router`: its requests are counted for each route, once for each `every` the
/// processor `cpu` says the process used and what was counted is said to the loop of `handle` to be kept, and the
/// answer of the system gives what `samples` read. It starts the sampling, so that it is called where the router is
/// built, in the engine's runtime.
pub fn measuring(
    router: Router,
    samples: store::Samples,
    handle: service::Handle,
    cpu: Box<dyn service::sampling::Cpu>,
    every: Duration,
) -> Router {
    let requests = Requests::default();
    let taking = requests.clone();
    tokio::spawn(service::sampling::run(
        handle,
        cpu,
        Box::new(move || taking.take()),
        every,
    ));
    reading(counting(router, requests), samples)
}

/// Reads the samples of the engine's load through this, in the answer of the system's route of `router`.
pub fn reading(router: Router, samples: store::Samples) -> Router {
    router.layer(axum::Extension(samples))
}

/// What was measured of the engine's load over the span of a read of the system.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Load {
    /// The latest day first: each day of the span, and each day a sample was kept on whatever the span.
    pub days: Vec<LoadDay>,
    /// What each route that was asked of in the span had asked of it, in the order of the method and the route.
    pub routes: Vec<RouteLoad>,
    /// Why the samples could not be read, where they could not; the days then say nothing of them.
    pub unreadable: Option<String>,
}

/// One day of the load.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadDay {
    /// When the day begins, in milliseconds since the start of 1970: counted in whole days from the latest week of the
    /// span that begins at or before it, with no week from the start of 1970.
    pub day: u64,
    /// How many works held a slot and how many had a round or a call of a tool under way, over the day: worked out of the
    /// works' records, as the weeks' are.
    pub occupancy: Occupancy,
    /// What the samples of the day say; none where none was kept on it.
    pub recorded: Option<Recorded>,
}

/// What the samples of a day say, summed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recorded {
    /// How many samples the day has, one for each minute the engine ran.
    pub minutes: u64,
    /// How long they cover in all, in milliseconds.
    pub span_ms: u64,
    pub requests: u64,
    pub failures: u64,
    pub aborted: u64,
    /// How long the answered requests took in all, in milliseconds.
    pub total_ms: u64,
    /// The processor time the engine's process used, in milliseconds.
    pub cpu_ms: u64,
    /// The processor of the busiest sample, in thousandths of a core.
    pub busiest_cpu_milli: u64,
    /// How long the loop took what came to it, in milliseconds.
    pub loop_busy_ms: u64,
    /// The longest the loop took one thing in a minute, the greatest of the day's, in milliseconds.
    pub loop_longest_ms: u64,
}

/// What the pages asked of one route over the span.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteLoad {
    pub method: String,
    pub route: String,
    pub requests: u64,
    pub failures: u64,
    pub aborted: u64,
    pub total_ms: u64,
    pub max_ms: u64,
}

impl Load {
    /// These days with what the samples say put in each, and the routes. Every day the samples were kept on is among
    /// the days, because the read of the system is asked for them.
    pub fn with(mut self, sampled: store::Sampled) -> Load {
        for day in sampled.days {
            let recorded = Recorded {
                minutes: day.minutes,
                span_ms: day.span_ms,
                requests: day.requests,
                failures: day.failures,
                aborted: day.aborted,
                total_ms: day.total_ms,
                cpu_ms: day.cpu_ms,
                busiest_cpu_milli: day.busiest_cpu_milli,
                loop_busy_ms: day.loop_busy_ms,
                loop_longest_ms: day.loop_longest_ms,
            };
            if let Some(held) = self.days.iter_mut().find(|held| held.day == day.day) {
                held.recorded = Some(recorded);
            }
        }
        self.routes = (sampled.routes.into_iter())
            .map(|route| RouteLoad {
                method: route.method,
                route: route.route,
                requests: route.requests,
                failures: route.failures,
                aborted: route.aborted,
                total_ms: route.total_ms,
                max_ms: route.max_ms,
            })
            .collect();
        self
    }

    /// The load where the samples could not be read, and why.
    pub fn unreadable(mut self, why: String) -> Load {
        self.unreadable = Some(why);
        self
    }
}
