//! The owner's pages: a JSON interface made for them, and the pages themselves, whose files the program gives
//! ([`page`]).
//!
//! The owner reads the flows on this page and has no other way to see them (Article 7), so the interface lists every
//! flow the engine runs and gives each definition as the page shows it: compiled, with every cell and block and who
//! writes and reads each, or the faults that keep it from compiling. A definition is read anew for every request, so
//! that an edit of its files shows when the page is loaded again; where an engine runs beside the page, the answers
//! also say which version of each flow it started with and whether the files read now make that version. A flow is
//! named by the name the engine started it under, which the address of its page holds.
//!
//! - `GET /api/v1/flows`: every flow, in the order the engine was given them, each as one row of the list
//!   ([`view::Listed`]).
//! - `GET /api/v1/flows/{name}`: the definition of that flow, with the version the engine runs ([`view::Shown`]).
//! - `GET /api/v1/flows/{name}/given`: what an agent is sent as the engine enters each agent's cell of that flow,
//!   part by part in the order sent ([`given::Given`]): the system prompt and the message as the engine makes them,
//!   every form of each part. With an engine beside the page, the flow and the files beside the flows are those it
//!   started with ([`Offered::installed`]), not those on the disk now.
//! - With the engine running, the items and the works ([`interface`], whose types are in [`works`], the items kept
//!   between reads in [`items_cache`]), and what needs whoever plans the work: what a mark has not seen of it, and
//!   with no mark everything that stands ([`attention`]).
//! - `GET /api/v1/engine/build`: the commit the program the engine runs as was built from ([`build`]), which installing a
//!   new build reads.
//! - `GET /api/v1/backup`: how the copies of the database stand ([`copies`]).
//! - The observations of the installation ([`observations`]).
//! - `GET /api/v1/system`: how the whole system went over a span of time ([`system`]).
//! - The views a cell reads by the tool `look`, which the engine's loop answers through [`look::Looking`], worked out by
//!   the same code as these pages; the tree of a project's items among them ([`tree`]).
//! - `GET` and `POST /api/v1/settings`, and its accounts: the installation's settings as their file writes them, and
//!   what the owner changes of them ([`settings`]), where the engine runs on settings.
//! - Any other path that is not under `/api/` is a file of the page, `index.html` when there is no such file.
//!
//! Wherever they are served, a request that could come from a page of another site is refused before it reaches a
//! route, by the module `guard`.

#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "the tests start programs of their own")
)]
#[cfg(test)]
#[macro_use]
extern crate test_support;

pub mod attention;
pub mod build;
pub mod copies;
pub mod did;
pub(crate) mod ended;
pub mod given;
mod guard;
pub mod interface;
pub mod item_texts;
pub mod items_cache;
pub mod load;
pub mod look;
pub mod machine;
pub mod observations;
pub mod outside;
pub mod overseer_messages;
pub mod page;
pub mod plan;
pub mod pulls;
pub mod record;
pub mod reserved;
pub mod settings;
pub mod system;
pub mod talks;
pub mod tree;
pub mod usage;
pub mod view;
pub mod works;

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use axum::middleware;
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{any, get};
use flow::{Compiled, Source};
use serde_json::json;

use crate::view::{Definition, Fault, Flow, Installed, Listed, Row, Shown, Summary};

pub use crate::copies::Copies;
pub use crate::ended::pages;

/// Reads a definition's files, or says why they cannot be read.
pub type Read = Box<dyn Fn() -> Result<Source, String> + Send + Sync>;

/// What the engine has, by name, for a definition: the sources outside a work and the engine's own acts.
pub type Has = Box<dyn Fn(&Source) -> flow::Has + Send + Sync>;

/// A flow the page offers: where its definition is read from, and what it is compiled against.
pub struct Offered {
    /// The name the flow is found by: the one the engine started it under.
    pub name: String,
    /// The definition shown.
    pub shown: Read,
    /// What each definition is compiled against.
    pub has: Has,
    /// What every agent is sent alike, as the program that carries the rounds out has it.
    pub alike: given::Alike,
    /// The flow the engine started with, whose version is [`installed_version`]; none where no engine runs beside the
    /// page. What the page says every agent is sent is taken from its files, not from the disk.
    pub installed: Option<Arc<Compiled>>,
}

/// Where the page's definitions come from: the flows it offers, in the order the engine was given them.
pub struct Flows(pub Vec<Offered>);

/// The text of a compiled definition as `GET /api/v1/flows/{name}` gives it, in the form the page's tests keep their copy
/// of it in: the JSON of the route's answer for a flow no engine runs beside the page, one value to a line, its keys in
/// order of their names, and a line break at the end. `wf-agents flow definition` writes it, and the test that holds the
/// copy to what the route gives is held to this text, so what the command writes is what that test wants.
pub fn definition_copy(compiled: &Compiled) -> Result<String, String> {
    let shown = Shown {
        installed: None,
        definition: Definition::Compiled {
            flow: Box::new(Flow::of(compiled)),
        },
    };
    let value = serde_json::to_value(&shown).map_err(|e| format!("the definition cannot be made JSON: {e}"))?;
    let mut text =
        serde_json::to_string_pretty(&value).map_err(|e| format!("the definition cannot be written: {e}"))?;
    text.push('\n');
    Ok(text)
}

/// The version of the flow the engine runs, which it keeps the flow by.
pub fn installed_version(flow: &Compiled) -> String {
    work::version_of(&flow.files).version
}

impl Offered {
    /// The definition in this directory, read with [`flow::read`], with what every agent is sent alike read from
    /// beside it: the directory that holds the flows is the one that holds this one. No project's checkout is known.
    pub fn dir(name: String, shown: PathBuf, has: Has) -> Self {
        let alike = given::Alike {
            root: shown.parent().map(PathBuf::from),
            flow: Some(shown.clone()),
            project: None,
        };
        Offered {
            name,
            shown: Box::new(move || flow::read(&shown).map_err(|e| format!("{}: {e}", shown.display()))),
            has,
            alike,
            installed: None,
        }
    }

    /// A definition read and compiled: as the page shows it, what it compiles to when it does, and the version its
    /// files make where they could be read.
    fn compile(&self, read: &Read) -> (Definition, Option<Compiled>, Option<String>) {
        let source = match read() {
            Ok(source) => source,
            Err(reason) => return (Definition::Unreadable { reason }, None, None),
        };
        let version = work::version_of(&source.files()).version;
        match flow::compile(&source, &(self.has)(&source)) {
            Ok(compiled) => (
                Definition::Compiled {
                    flow: Box::new(Flow::of(&compiled)),
                },
                Some(compiled),
                Some(version),
            ),
            Err(faults) => (
                Definition::Faults {
                    faults: faults.iter().map(Fault::of).collect(),
                },
                None,
                Some(version),
            ),
        }
    }

    fn installed(&self, on_disk: Option<String>) -> Option<Installed> {
        (self.installed.as_ref()).map(|flow| {
            let version = installed_version(flow);
            Installed {
                same: on_disk.map(|on_disk| on_disk == version),
                version,
            }
        })
    }

    fn definition(&self) -> Shown {
        let (definition, _, on_disk) = self.compile(&self.shown);
        Shown {
            installed: self.installed(on_disk),
            definition,
        }
    }

    fn row(&self) -> Row {
        let (definition, _, on_disk) = self.compile(&self.shown);
        Row {
            name: self.name.clone(),
            installed: self.installed(on_disk),
            summary: Summary::of(&definition),
        }
    }

    fn given(&self) -> given::Given {
        match &self.installed {
            Some(installed) => given::given_installed(installed, &self.alike),
            None => match self.compile(&self.shown).1 {
                Some(compiled) => given::given(&compiled, &self.alike),
                None => given::Given::NotCompiled,
            },
        }
    }
}

impl Flows {
    /// The one flow in this directory, named by the directory's name: see [`Offered::dir`]. A directory with no final
    /// name names no flow, which is a fault of the caller and is not given the empty name.
    pub fn dirs(shown: PathBuf, has: Has) -> Self {
        let name = shown
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| panic!("{} names no flow: it has no final name", shown.display()));
        Flows(vec![Offered::dir(name, shown, has)])
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|offered| offered.name == name)
    }
}

/// The interface, over these definitions, with the items and the works of the engine's loop, whose items
/// are added at these levels, to these projects, and what needs whoever plans the work, by these times, these talks and
/// these messages of the overseer's.
pub fn with_works(
    flows: Flows,
    handle: service::Handle,
    levels: service::Levels,
    projects: service::Projects,
    times: attention::Times,
    (talks, overseer): (talks::Talks, overseer_messages::OverseerMessages),
) -> Router {
    router(flows).merge(interface::router(handle, levels, projects, times, (talks, overseer)))
}

/// [`with_works`], reading the items through this cache, which the caller keeps to see what it has worked out.
pub fn with_works_over(
    flows: Flows,
    cache: Arc<items_cache::ItemsCache>,
    handle: service::Handle,
    levels: service::Levels,
    projects: service::Projects,
    times: attention::Times,
    (talks, overseer): (talks::Talks, overseer_messages::OverseerMessages),
) -> Router {
    router(flows).merge(interface::router_over(
        cache,
        handle,
        levels,
        projects,
        times,
        (talks, overseer),
    ))
}

/// [`with_works`], over the levels, the projects and the times in a cell that settings put in force while the engine
/// runs replace, with the route of how the copies of the database stand: of those a cell tells of, or of none.
pub fn with_works_live(
    flows: Flows,
    handle: service::Handle,
    standing: Arc<service::Swap<service::Standing>>,
    read: (talks::Talks, overseer_messages::OverseerMessages),
    copies: Option<Arc<service::Swap<Copies>>>,
) -> Router {
    router(flows)
        .merge(interface::router_live(handle.clone(), standing, read, copies.clone()))
        .merge(copies::router_live(handle, copies))
}

/// The same, with the route of how the copies of the database stand: of those the engine keeps, or of none.
pub fn with_works_and_copies(
    flows: Flows,
    handle: service::Handle,
    levels: service::Levels,
    projects: service::Projects,
    times: attention::Times,
    read: (talks::Talks, overseer_messages::OverseerMessages),
    copies: Option<Copies>,
) -> Router {
    with_works_live(
        flows,
        handle,
        service::Standing::cell(levels, projects, times),
        read,
        copies.map(service::Swap::new),
    )
}

/// The interface, over these definitions.
pub fn router(flows: Flows) -> Router {
    Router::new()
        .route("/api/v1/flows", get(list))
        .route("/api/v1/flows/{name}", get(definition))
        .route("/api/v1/flows/{name}/given", get(given))
        .route("/api/{*rest}", any(no_such))
        .with_state(Arc::new(flows))
}

/// Serves the interface and the page of these files on this listener, until the process ends. Every request passes the
/// guard first, whatever route it is for, so that no route has to remember it.
pub async fn serve(listener: tokio::net::TcpListener, router: Router, page: page::Files) -> std::io::Result<()> {
    let own = guard::Own::at(listener.local_addr()?.port());
    axum::serve(
        listener,
        page::with_page(router, page).layer(middleware::from_fn_with_state(own, guard::guard)),
    )
    .await
}

async fn list(State(flows): State<Arc<Flows>>) -> Response {
    off_the_server(move || Listed {
        flows: flows.0.iter().map(Offered::row).collect(),
    })
    .await
}

async fn definition(State(flows): State<Arc<Flows>>, Path(name): Path<String>) -> Response {
    let Some(at) = flows.position(&name) else {
        return no_such_flow(&name);
    };
    off_the_server(move || flows.0[at].definition()).await
}

async fn given(State(flows): State<Arc<Flows>>, Path(name): Path<String>) -> Response {
    let Some(at) = flows.position(&name) else {
        return no_such_flow(&name);
    };
    off_the_server(move || flows.0[at].given()).await
}

fn no_such_flow(name: &str) -> Response {
    fail(StatusCode::NOT_FOUND, format!("no such flow: {name}"))
}

/// Reads the disk on a thread of its own, off the threads that serve requests, and answers with what it made.
async fn off_the_server<T, F>(f: F) -> Response
where
    T: serde::Serialize + Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    match tokio::task::spawn_blocking(f).await {
        Ok(view) => Json(view).into_response(),
        Err(e) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("the definition could not be read: {e}"),
        ),
    }
}

async fn no_such(uri: Uri) -> Response {
    fail(StatusCode::NOT_FOUND, format!("no such path: {}", uri.path()))
}

fn fail(status: StatusCode, error: String) -> Response {
    (status, Json(json!({ "error": error }))).into_response()
}
