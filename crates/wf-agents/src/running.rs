//! `wf-agents run`: the engine as a process. It drives every work the store in the data directory holds, on the flows
//! it is given, and serves the owner's pages over it. What carries the works out is the real carriers, as the
//! installation's settings say (the crate `carry`), or, given a script, agents, engine acts and tools that follow it.
//! It stops when the engine's loop stops, saying why; started again, it goes on from the store, every work held where
//! works were going on, until the owner lets them on (crate `driver`). An item is added at one
//! of the levels the settings name; with a script, at the one level a script's engine has.
//!
//! Before it touches the store it holds the data directory and has its port, so that an engine that cannot serve
//! hands nothing out, and two engines never drive the same works: each would give every round under way to its own
//! carriers, and both would carry it out.
//!
//! `wf-agents settings check` is the engine's start without the engine: it reads what the start reads, and what the
//! engine reads of the outside, and changes nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions, TryLockError};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use carry::look::Account;
use flow::{Compiled, Has, Source};
use service::{Carriers, Levels, Projects, Script, Scripted, Service, Standing, Swap, SystemClock};
use store::Store;

use crate::applying::{self, Applying, Watching};
use crate::carried;

/// The file in the data directory whose lock says that an engine runs on it.
const HELD: &str = "engine.lock";

/// What a flow run here may name: what every definition is compiled against. Of the sources, this process writes the
/// driver's, whether the items an item depends on have ended, that the work started, whether its
/// item runs, the records of entries of a project's architect, whether the architects answer the owner's questions, and
/// `session`, as a line one of whose cells is given it begins a new session; a carrier writes `tree`, as it reads the
/// design tree on the work's branch after a round that committed to it, and, with the real carriers, `main`, through
/// the acts' watch of main. A block of a source that nothing has written yet stays unwritten, and a cell that reads one
/// starts from no version of it.
fn has(dir: &Path, source: &Source) -> Has {
    crate::has_of(dir, source)
}

/// The flows the engine runs.
pub enum Flows {
    /// The flows in these directories, in the order the flow page lists them.
    Directories(Vec<PathBuf>),
    /// Every flow the program carries, in the order of their names, which is the order the flow page lists them: the
    /// engine takes the files they are carried in out into the data directory as it starts.
    Carried,
}

/// What carries the works out.
pub enum With {
    /// Agents, engine acts and tools that follow the script in this file.
    Script(PathBuf),
    /// The real carriers, as the settings in this file say.
    Settings(PathBuf),
}

/// What carries the works out, read and checked: a script, or the settings with what is written beside the flows.
enum Read {
    Script(Script),
    /// The settings, and what is written beside the flows: what the acts write and the agents' rounds are told, and
    /// what the form of a return and the system prompts are made of; and the text of the settings' file as it was read.
    Settings(Box<carry::Settings>, Box<flow::agents::Agents>, String),
}

/// The name an engine that runs on a script keeps the accounts added under it for. It runs no agents' program, so
/// these accounts are no credential of any program and no engine that runs one uses them.
const SCRIPTED_PROGRAM: &str = "script";

impl Read {
    /// What the launch of an engine that runs on this is kept with: the program, the agents' programs it can run, those
    /// the settings give a table of (a script runs [`SCRIPTED_PROGRAM`] alone), and the text of the settings' file as it
    /// was read where it was read; a script reads none.
    fn launch(&self) -> driver::Launch {
        match self {
            Read::Script(_) => driver::Launch::new(crate::VERSION, &[SCRIPTED_PROGRAM]),
            Read::Settings(settings, _, text) => {
                let runnable = runnable(settings);
                let runnable: Vec<&str> = runnable.iter().map(String::as_str).collect();
                driver::Launch::new(crate::VERSION, &runnable).with_settings(text)
            }
        }
    }
}

/// The agents' programs the engine can run on these settings: those they give a table of that the binary registers, by
/// their names.
fn runnable(settings: &carry::Settings) -> Vec<String> {
    (settings.programs(&crate::programs()).into_iter())
        .map(|program| program.name().to_string())
        .collect()
}

/// The address the works page is printed at.
pub fn works_page(address: SocketAddr) -> String {
    format!("http://{address}/#/works")
}

/// Runs the engine on the data directory. `new` says that the directory is to get a store of its own: a directory that
/// holds a store is run in as it is, and one that holds none is run in only with it, so that a directory that is no data
/// directory is never made into one by being named. That is asked before anything is made in the directory, the hold
/// and the program's flows included.
pub fn run(data: &Path, flows: &Flows, with: With, port: u16, new: bool) -> ExitCode {
    // A panic is a line of the log like any other, with its time.
    engine_log::say_panics();
    // Before anything is opened or started, so that everything the engine runs has the room.
    if let Err(why) = crate::open_files::raise() {
        engine_log::say!("{why}");
    }
    if let Some(why) = directory_refusal(data, new) {
        engine_log::say!("{why}");
        return ExitCode::FAILURE;
    }
    // The program's own flows are taken out only once the data directory is held, so that a second engine that is
    // refused changes nothing of the files the first runs on.
    let (mut held, dirs) = match flows {
        Flows::Directories(dirs) => (None, dirs.clone()),
        Flows::Carried => match take_program_flows(data, carried::FLOWS) {
            Ok((held, dirs)) => (Some(held), dirs),
            Err(why) => {
                engine_log::say!("{why}");
                return ExitCode::FAILURE;
            }
        },
    };
    let dirs = &dirs[..];
    // The flows are all beside one directory, so the first one's tells which project's checkout holds them.
    let Some(first) = dirs.first() else {
        engine_log::say!("no flow is given: the engine runs on at least one");
        return ExitCode::FAILURE;
    };
    // The settings' file, which the page shows and the owner changes there.
    let settings_file = match &with {
        With::Settings(file) => Some(file.clone()),
        With::Script(_) => None,
    };
    // The one project of a script's items, named before what carries the works out is read.
    let scripted = script_projects(&with);
    let reading = read(dirs, &with, data);
    for line in reading.faults.iter().chain(&reading.held) {
        engine_log::say!("{line}");
    }
    let Some((flows, with)) = reading.ready() else {
        return ExitCode::FAILURE;
    };
    // Held until the process ends.
    let _held = match held.take() {
        Some(held) => held,
        None => match hold(data) {
            Ok(held) => held,
            Err(why) => {
                engine_log::say!("{why}");
                return ExitCode::FAILURE;
            }
        },
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(e) => {
            engine_log::say!("the engine cannot start: {e}");
            return ExitCode::FAILURE;
        }
    };
    // The loop runs on this thread, and the server of the pages on the runtime's other threads ([`loop_and_server`]),
    // so that what the loop does with the store holds up none of the threads that serve the pages or carry out the
    // rounds.
    runtime.block_on(async move {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let listener = match tokio::net::TcpListener::bind(address).await {
            Ok(listener) => listener,
            Err(e) => {
                engine_log::say!("{address}: {e}");
                return ExitCode::FAILURE;
            }
        };
        let address = match listener.local_addr() {
            Ok(address) => address,
            Err(e) => {
                engine_log::say!("{address}: {e}");
                return ExitCode::FAILURE;
            }
        };
        let store = match Store::open(data.join(store::FILE)) {
            Ok(store) => store,
            Err(fault) => {
                let words = service::store_fault_words(&fault);
                engine_log::say!(
                    "{}: the store cannot be opened: {words}",
                    data.join(store::FILE).display()
                );
                return ExitCode::FAILURE;
            }
        };
        // The store keeps no text of a result of a tool whose file says its results are not kept: the records keep that
        // each call was answered, and when. A script reads no tool's file, and its store keeps every result.
        let store = match &with {
            Read::Settings(_, beside, _) => store.not_keeping_results_of(beside.results_not_kept()),
            Read::Script(_) => store,
        };
        let levels = match &with {
            Read::Script(_) => script_levels(),
            Read::Settings(settings, ..) => match settings.levels() {
                Ok(levels) => levels,
                Err(why) => {
                    engine_log::say!("{why}");
                    return ExitCode::FAILURE;
                }
            },
        };
        // The file of the tool `look`, whose views the loop answers a call of by the page's code, where the files beside
        // the flows have the tool. A script reads no tool's file, and its engine has no such tool. The views are made
        // once the carriers are, as they take the accounts' programs from them: the list the Settings page reads.
        let look_tool = match &with {
            Read::Script(_) => None,
            Read::Settings(_, beside, _) => beside.tools.get(service::LOOK).cloned(),
        };
        // The tool `act`, whose batches the loop makes with the driver it holds, where the files beside the flows have
        // it: the items it adds and changes are checked against the installation's levels. A script reads no tool's
        // file, and its engine has no such tool.
        let acting: Option<Arc<service::Acting>> = match &with {
            Read::Script(_) => None,
            Read::Settings(_, beside, _) => (beside.tools.get(driver::batch::ACT)).map(|tool| {
                Arc::new(service::Acting {
                    tool: tool.clone(),
                    levels: levels.clone(),
                })
            }),
        };
        // What the pages read of the settings: the levels and the projects of the items, and the times `wf-agents wait`
        // goes by (the settings' table, or, for a script, which has no settings, what the settings take where the table
        // is left out), and the settings as the page shows them. Settings put in force while the engine runs replace them.
        let (running, standing) = match &with {
            Read::Script(_) => {
                let (turn, queued, machine) = carry::Wait::default().ms();
                let times = service::Times { turn, queued, machine };
                (None, Standing::cell(levels.clone(), scripted.clone(), times))
            }
            Read::Settings(settings, ..) => match applying::Cells::of(settings, levels.clone()) {
                Ok((json, standing)) => (Some(Swap::new(json)), Swap::new(standing)),
                Err(why) => {
                    engine_log::say!("{why}");
                    return ExitCode::FAILURE;
                }
            },
        };
        // The checkout of the project whose repository holds the flows, for what the page shows an agent is sent,
        // its declaration (`wf-agents.toml`) and its files being read there; none where no project's does, as with a
        // script.
        let project = match &with {
            Read::Script(_) => None,
            Read::Settings(settings, ..) => holding(settings, first),
        };
        // What the block of main says as a watch reads its head, in the words its definition gives: the same in every
        // flow, whose engine's data are shared. Filled with the name of the project's main branch, which the settings give.
        // The compiler refuses a block of main that gives none; where no flow has a block of main, the head is said as it
        // is, and no block takes it.
        let main_says: Option<String> = (flows.iter().flat_map(|flow| flow.blocks.values()))
            .find(|block| block.writers.outside.as_deref() == Some(carry::MAIN))
            .map(|block| block.writes.must(driver::TEXT).to_string());
        // The copies of the database are kept where the real carriers are, as the settings say; a script keeps none.
        let mut copies: Option<Keeping> = None;
        // What puts settings in force, where the carriers are the real ones.
        let mut carrying: Option<Arc<carry::Carrying>> = None;
        // What the launch is kept with: the program, and the text of the settings where they were read.
        let launch = with.launch();
        // What the page's check of a text as the settings is made with, and what puts them in force: the carriers, once
        // they are made; a script has none.
        let mut setup: Option<Setup> = None;
        let (mut carriers, watches, readings): (Carriers, Vec<carry::ProjectWatch>, Vec<store::DeclarationReading>) =
            match with {
                Read::Script(script) => (Scripted::new(script).carriers(&scripted), Vec::new(), Vec::new()),
                Read::Settings(settings, beside, _) => {
                    let judged = settings_file.map(|file| (file, flows.clone(), (*beside).clone()));
                    let works = kept_works(&settings.projects);
                    match keeping(data, settings.backup.as_ref(), settings.github_app.as_ref(), works) {
                        Ok(keeping) => copies = Some(keeping),
                        Err(why) => {
                            engine_log::say!("{why}");
                            return ExitCode::FAILURE;
                        }
                    }
                    match carry::carry(*settings, crate::programs(), data, *beside, &flows) {
                        Ok(carried) => {
                            setup = judged.map(|(file, flows, beside)| Setup {
                                file,
                                flows,
                                beside,
                                shown: carried.shown.clone(),
                            });
                            carrying = Some(carried.carrying.clone());
                            (carried.carriers, carried.watches, carried.readings)
                        }
                        Err(why) => {
                            engine_log::say!("The carriers cannot be made: {why}");
                            return ExitCode::FAILURE;
                        }
                    }
                }
            };
        // A file of the tool that gives no bounds keeps the engine from starting.
        carriers.views = match look_tool {
            None => None,
            Some(tool) => match web::look::Looking::live(tool, standing.clone(), carriers.account_programs.clone()) {
                Ok(looking) => Some(Arc::new(looking) as Arc<dyn service::Views>),
                Err(why) => {
                    engine_log::say!("{why}");
                    return ExitCode::FAILURE;
                }
            },
        };
        carriers.acting = acting;
        // The lines of the flows whose rounds run above their item's level, which the page names.
        let raised = raised_lines(&flows);
        // Each flow the engine starts with: the page says what an agent is sent from its files, and its version beside
        // the files it reads.
        let compiled: Vec<(String, Arc<Compiled>)> = (flows.iter())
            .map(|flow| (flow.name.clone(), Arc::new(flow.clone())))
            .collect();
        // The runs of each nightly workflow whose steps the store holds readings of: the watch reads the others.
        let kept_runs = match store.main_runs_kept() {
            Ok(kept) => kept,
            Err(fault) => {
                engine_log::say!("The engine cannot start: {fault}.");
                return ExitCode::FAILURE;
            }
        };
        // The runs of each nightly workflow that lists the project's tests whose lists the store holds.
        let store_listed = store.nightly_runs_listed();
        let listed_runs = match store_listed {
            Ok(listed) => listed,
            Err(fault) => {
                engine_log::say!("The engine cannot start: {fault}.");
                return ExitCode::FAILURE;
            }
        };
        // The starts of the nightly workflows the engine asks GitHub for are kept in the store's file, which is opened, each
        // before the request is sent: through connections of their own, so that the watch has one stored before it sends.
        let starts: Arc<dyn carry::Starts> = match store::NightlyStarts::open(data.join(store::FILE)) {
            Ok(starts) => Arc::new(starts),
            Err(fault) => {
                engine_log::say!("The engine cannot start: {fault}.");
                return ExitCode::FAILURE;
            }
        };
        let builders = match &carrying {
            Some(carrying) => carrying.monitor_builders(),
            None => service::machine::History::new(Arc::new(SystemClock)),
        };
        // Settled works leave the driver as it opens. Read their recent jobs before that.
        let pages = web::pages();
        let history = builders.clone();
        let (mut service, inbox) = match Service::open_with(
            Box::new(store),
            flows,
            carriers,
            Arc::new(SystemClock),
            launch.with_declarations(&readings),
            Some(Box::new(move |driver, number| {
                if let Some(kept) = driver.work(number) {
                    history.restore(kept)
                }
                pages(driver, number)
            })),
        ) {
            Ok(opened) => opened,
            Err(fault) => {
                engine_log::say!("The engine cannot start: {fault}.");
                return ExitCode::FAILURE;
            }
        };
        for kept in service.driver().unsettled() {
            builders.restore(kept)
        }
        // What the engine read of each project's declaration as it started is kept by the loop, as what it reads after.
        for reading in readings {
            service.handle().declaration_read(reading);
        }
        // The tasks that follow each project's main, which the settings put in force while the engine runs add to and take
        // from as they add and take away projects.
        let watching = Arc::new(Watching::new(
            service.handle(),
            main_says,
            (kept_runs, listed_runs),
            starts,
        ));
        for watched in watches {
            watching.watch(watched);
        }
        // The page lays out what an agent is sent as a cell is entered, read from beside each flow, with the project's own
        // files as its checkout holds them. The flows are offered in the order they were given, each by the name the
        // engine keeps it under.
        let offered = (dirs.iter().zip(compiled))
            .map(|(dir, (name, installed))| {
                let in_dir = dir.clone();
                let mut offered =
                    web::Offered::dir(name, dir.clone(), Box::new(move |source: &Source| has(&in_dir, source)));
                offered.alike.project = project.clone();
                offered.installed = Some(installed);
                offered
            })
            .collect();
        let flows_shown = web::Flows(offered);
        // One task keeps the copies, a step at a time, with the time the loop reads from its clock; an engine that
        // keeps none says so on the route of the copies.
        let handle = service.handle();
        let about = copies.as_ref().map(|keeping| Swap::new(keeping.about()));
        let applying = carrying.map(|carrying| {
            let cells = applying::Cells {
                running: running
                    .clone()
                    .expect("the settings of real carriers give a cell for them as JSON"),
                standing: standing.clone(),
                copies: about.clone(),
            };
            Arc::new(Applying::new(
                carrying,
                handle.clone(),
                watching.clone(),
                cells,
                data.to_path_buf(),
            ))
        });
        if let (Some(keeping), Some(applying)) = (copies, &applying) {
            applying.keep(keeping);
        }
        // The talks between the owner and the architect are kept in the store's file, which the loop has opened, each
        // message with its item's work: they are read from the file through connections of their own.
        let talks = match web::talks::Talks::open(data.join(store::FILE)) {
            Ok(talks) => talks,
            Err(fault) => {
                let words = service::store_fault_words(&fault);
                engine_log::say!("The talks of the items cannot be read: {words}.");
                service.fail_launch(format!("the talks of the items cannot be read: {words}"));
                return ExitCode::FAILURE;
            }
        };
        // The messages between the overseer and each project's architect are kept in the same file, a request with the
        // batch that makes it: they are read from the file through connections of their own as well.
        let overseer = match web::overseer_messages::OverseerMessages::open(data.join(store::FILE)) {
            Ok(overseer) => overseer,
            Err(fault) => {
                let words = service::store_fault_words(&fault);
                engine_log::say!("The overseer's messages cannot be read: {words}.");
                service.fail_launch(format!("the overseer's messages cannot be read: {words}"));
                return ExitCode::FAILURE;
            }
        };
        let read = (talks, overseer);
        let router = web::with_works_live(flows_shown, handle, standing.clone(), read, about)
            .merge(web::machine::router(builders));
        // The observations are read, added to and changed through connections of their own to the store's file.
        let router = router.merge(web::observations::router(
            service.handle(),
            data.join(store::FILE),
            standing.clone(),
        ));
        let install = match (setup, running, applying) {
            (Some(setup), Some(running), Some(applying)) => Some(installed(live(setup, applying), running, raised)),
            _ => None,
        };
        let router = match install {
            Some(install) => router.merge(web::settings::router(install, service.handle())),
            None => router,
        };
        // The program says the commit it was built from, which installing a build reads from the engine it started.
        let router = router.merge(web::build::router(crate::COMMIT));
        // What the engine measures of its own load: the pages' requests are counted for each route, the samples are read
        // from the store's file through a connection of their own, and once for each stretch what the process used of the
        // processor and what was asked of each route is said to the loop, which keeps it.
        let samples = match store::Samples::open(data.join(store::FILE)) {
            Ok(samples) => samples,
            Err(fault) => {
                let words = service::store_fault_words(&fault);
                engine_log::say!("The samples of the engine's load cannot be read: {words}.");
                service.fail_launch(format!("the samples of the engine's load cannot be read: {words}"));
                return ExitCode::FAILURE;
            }
        };
        // The store's log is checkpointed beside the loop, on a connection of its own.
        let checkpoints = match store::Checkpoints::open(data.join(store::FILE)) {
            Ok(checkpoints) => checkpoints,
            Err(fault) => {
                let words = service::store_fault_words(&fault);
                engine_log::say!("The store's log cannot be checkpointed: {words}.");
                service.fail_launch(format!("the store's log cannot be checkpointed: {words}"));
                return ExitCode::FAILURE;
            }
        };
        tokio::spawn(service::checkpointing::run(checkpoints, service::checkpointing::EVERY));
        let router = web::load::measuring(
            router,
            samples,
            service.handle(),
            Box::new(crate::processor::ProcessCpu),
            service::sampling::EVERY,
        );
        // A signal that ends the program ends the launch as the loop keeps it, and the process ends as it does where the
        // owner asked it to stop at once. It is taken before the engine says where it serves, which is what whoever starts it
        // waits for, so that none that comes after is left to end the program as it is.
        let signals = match Signals::new() {
            Ok(signals) => signals,
            Err(why) => {
                engine_log::say!("The engine cannot take the signals that end it: {why}");
                service.fail_launch(format!("the engine cannot take the signals that end it: {why}"));
                return ExitCode::FAILURE;
            }
        };
        let signalled = service.handle();
        tokio::spawn(end_on_signals(
            signals,
            move |name| {
                engine_log::say!("The program was sent {name}: the engine stops.");
                signalled.ending(store::EndHow::Signal, format!("the program was sent {name}"));
            },
            |name, status| {
                engine_log::say!(
                    "The program was sent {name} again before the engine had stopped: it ends now, and the launch \
                     keeps no end if the loop did not keep it."
                );
                engine_log::left_out();
                std::process::exit(status)
            },
        ));
        engine_log::say!("The owner's pages are at {}", works_page(address));
        let launched = service.driver().launched().clone();
        engine_log::say!("wf-agents {} launch {} began", launched.program, launched.id.0);
        if service.driver().scope().is_empty() {
            engine_log::say!(
                "No item is open: nothing runs until the owner starts it, with Start on the page or `wf-agents open \
                 --all`."
            );
        }
        let server_ended = service.handle();
        let ended = loop_and_server(service.run(inbox), web::serve(listener, router, page::FILES), |why| {
            server_ended.ending(store::EndHow::Server, format!("the server of the pages ended: {why}"));
        })
        .await;
        engine_log::left_out();
        match ended {
            Ended::Loop(Ok(store::EndHow::Stopped)) => {
                engine_log::say!("The engine stopped, as it was asked to. Started again, it goes on from the store.");
                return ExitCode::SUCCESS;
            }
            Ended::Loop(Ok(store::EndHow::Signal)) => {
                engine_log::say!(
                    "The engine stopped, on the signal it was sent. Started again, it goes on from the store."
                );
                return ExitCode::SUCCESS;
            }
            Ended::Loop(Ok(how)) => {
                engine_log::say!(
                    "The engine stopped, its launch ended as {how:?}. Started again, it goes on from the store."
                );
            }
            Ended::Loop(Err(fault)) => {
                engine_log::say!("The engine stopped: {fault}. Started again, it goes on from the store.");
            }
            Ended::Server(why) => {
                engine_log::say!(
                    "The server of the pages stopped: {why}. Started again, the engine goes on from the store."
                );
            }
        }
        ExitCode::FAILURE
    })
}

/// Which of the engine's loop and the server of the pages ended first: the loop, with what it gave; or the server,
/// in words.
#[derive(Debug)]
enum Ended<T> {
    Loop(T),
    Server(String),
}

/// Runs the engine's loop on this thread and the server of the pages on the runtime's other threads, until either
/// ends. The server is spawned, not waited on together with the loop on this thread, where it would accept no
/// connection while the loop takes one thing, such as a read of every work.
/// Where the server ends first, `server_ended` is told why, and is to end the loop, which is waited for so that it keeps
/// how the launch ended before the process does.
async fn loop_and_server<L, S>(engine: L, server: S, server_ended: impl FnOnce(&str)) -> Ended<L::Output>
where
    L: Future,
    S: Future<Output = std::io::Result<()>> + Send + 'static,
{
    let mut served = tokio::spawn(server);
    tokio::pin!(engine);
    tokio::select! {
        ended = &mut engine => Ended::Loop(ended),
        served = &mut served => {
            let why = match served {
                Ok(Ok(())) => "it ended".to_string(),
                Ok(Err(e)) => e.to_string(),
                Err(e) => format!("it failed: {e}"),
            };
            server_ended(&why);
            // What the loop gives is the end the server's was told to it as, which `why` says.
            engine.await;
            Ended::Server(why)
        }
    }
}

/// The signals that end the program, which the engine takes in place of being ended by them, so that how it ended is
/// kept.
struct Signals {
    terminate: tokio::signal::unix::Signal,
    interrupt: tokio::signal::unix::Signal,
    hang_up: tokio::signal::unix::Signal,
}

impl Signals {
    fn new() -> std::io::Result<Signals> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Signals {
            terminate: signal(SignalKind::terminate())?,
            interrupt: signal(SignalKind::interrupt())?,
            hang_up: signal(SignalKind::hangup())?,
        })
    }

    /// The name of the first of them that comes, and the status a program that a signal ended has.
    async fn first(&mut self) -> (&'static str, i32) {
        use tokio::signal::unix::SignalKind;
        let (name, kind) = tokio::select! {
            _term = self.terminate.recv() => ("TERM", SignalKind::terminate()),
            _int = self.interrupt.recv() => ("INT", SignalKind::interrupt()),
            _hup = self.hang_up.recv() => ("HUP", SignalKind::hangup()),
        };
        (name, 128 + kind.as_raw_value())
    }
}

/// Takes the signals that end the program. The first is given to `first`, which is to end the launch through the loop;
/// that works only where the loop takes the message. Where it does not (it is held in one long call, or it has failed
/// and not returned), a second signal is given to `again` with the status a program ended by it has, which ends the
/// program, as the signal would have before the engine took them.
async fn end_on_signals(mut signals: Signals, first: impl FnOnce(&'static str), again: impl FnOnce(&'static str, i32)) {
    let (name, _) = signals.first().await;
    first(name);
    let (name, status) = signals.first().await;
    again(name, status);
}

/// What the page's check of a text as the settings is made with, and what it shows beside them.
struct Setup {
    /// The settings' file.
    file: PathBuf,
    /// The flows the engine runs, which a text as the settings is checked against.
    flows: Vec<Compiled>,
    /// What is written beside the flows.
    beside: flow::agents::Agents,
    /// Each project's declaration as the carriers go on with it, or why the project is held.
    shown: Arc<carry::refresh::Shown>,
}

/// What the page's judgment of a text as the settings, and its putting the text in force, are made of, once the carriers
/// are made.
fn live(
    setup: Setup,
    applying: Arc<Applying>,
) -> (
    PathBuf,
    web::settings::StartCheck,
    web::settings::Apply,
    web::settings::ShownDeclarations,
) {
    let Setup {
        file,
        flows,
        beside,
        shown,
    } = setup;
    let (carrying, data) = (applying.carrying().clone(), applying.data().to_path_buf());
    let start: web::settings::StartCheck = Box::new(move |text, judging| {
        let unusable = |settings: &carry::Settings| carrying.unusable_under(settings);
        started_on(
            text,
            (&flows, &beside, &data),
            (&carrying.settings(), &unusable),
            judging,
        )
    });
    let apply: web::settings::Apply = Box::new(move |text| {
        let applying = applying.clone();
        Box::pin(async move { applying.apply(text).await })
    });
    (file, start, apply, Box::new(move || declarations_shown(shown.now())))
}

/// The settings as the page shows them: their file, read as the engine reads it, beside those the engine runs with, which
/// putting settings in force replaces. The projects' declarations are those the carriers hold ([`declarations_shown`]).
///
/// What the page may change of them is the engine's own table of keys ([`key_facts`]). What the engine would find wrong
/// as it starts on a text as its settings, and what keeps it from putting it in force as it runs, is checked by
/// [`started_on`], with the flows and the files beside them that the engine runs on; a text is put in force by
/// [`Applying::apply`].
fn installed(
    (file, start, apply, declarations): (
        PathBuf,
        web::settings::StartCheck,
        web::settings::Apply,
        web::settings::ShownDeclarations,
    ),
    running: Arc<Swap<serde_json::Value>>,
    raised: Vec<web::settings::RaisedLine>,
) -> web::settings::Install {
    web::settings::Install {
        file,
        read: Box::new(|text| {
            let settings = carry::Settings::read(text, &crate::programs())?;
            settings.levels()?;
            serde_json::to_value(&settings).map_err(|e| e.to_string())
        }),
        running,
        declarations,
        git: Box::new(carry::git::blocking_settings),
        programs: (crate::programs().programs())
            .map(|program| web::settings::Registered {
                name: program.name().to_string(),
                priced: !program.reports_cost(),
                compact_range: program.compact_range(),
                logins: program.logins(program.name()).is_some(),
                cache_minutes: program.cache_ms().map(|ms| ms / 60_000),
            })
            .collect(),
        raised,
        keys: key_facts(),
        start,
        apply,
        ask_models: Box::new(|name, command| {
            Box::pin(async move {
                let programs = crate::programs();
                let program = (programs.get(&name)).ok_or_else(|| format!("the engine has no program {name}"))?;
                let (at, models) = carry::models::ask(program.as_ref(), &command).await?;
                Ok((at.0, models))
            })
        }),
    }
}

/// The lines of the flows whose rounds run above their item's level, each once by its name, in the order the flows are
/// given and their cells walk: the page names them where it says what runs a level above the item.
fn raised_lines(flows: &[Compiled]) -> Vec<web::settings::RaisedLine> {
    let mut raised: Vec<web::settings::RaisedLine> = Vec::new();
    for spec in flows.iter().flat_map(|flow| &flow.cells) {
        let Some(line) = &spec.line else { continue };
        if spec.levels_above > 0 && !raised.iter().any(|r| &r.line == line) {
            raised.push(web::settings::RaisedLine {
                line: line.clone(),
                above: spec.levels_above,
            });
        }
    }
    raised
}

/// The keys of the settings the page changes, as the engine's table gives each: the shape of its value and what the
/// engine takes where the file leaves it out. The keys the file alone changes are not among them.
fn key_facts() -> Vec<web::settings::KeyFacts> {
    use carry::settings::{KeyDefault, Kind, Listed};
    use web::settings::{Change, Fallback};
    (carry::settings::page_keys().into_iter())
        .map(|key| web::settings::KeyFacts {
            path: key.path.split('.').map(String::from).collect(),
            change: match key.kind {
                Kind::Name => Change::Name,
                Kind::Count => Change::Count,
                Kind::Dollars => Change::Dollars,
                Kind::Price => Change::Price,
                Kind::Level => Change::Level,
                Kind::Project => Change::Project,
                Kind::Names => Change::Names,
                Kind::Effort => Change::Effort,
            },
            default: match key.default {
                KeyDefault::Value(value) => Fallback::of(&value),
                KeyDefault::Unset => Fallback::Unset,
                KeyDefault::Required => Fallback::Required,
            },
            least: key.least,
            at_most: key.at_most.map(String::from),
            listed: (key.listed.iter())
                .map(|from| {
                    from.map(|from| match from {
                        Listed::Programs => web::settings::Listed::Programs,
                        Listed::Levels => web::settings::Listed::Levels,
                    })
                })
                .collect(),
        })
        .collect()
}

/// The judgment of settings that says, in words, each project the engine goes on with that cannot be used under them.
type UnusableUnder<'a> = &'a dyn Fn(&carry::Settings) -> Vec<String>;

/// What the engine would find wrong as it starts on this text as its settings, which projects it would hold, and what
/// keeps the engine that runs from putting it in force: the checks of [`read`] that the settings bear on, run with the
/// flows and the files beside them the engine runs on, the same functions and not copies of them; that the program of the
/// account in use has a table in them; that they take nothing away from works that have not ended
/// ([`carry::settings::takes_away`]); and that each project the engine goes on with can be used with them. The page's
/// save and restart judge a text by it, and the loop's step puts settings in force by the same rule of what they take
/// away.
fn started_on(
    text: &str,
    (flows, beside, data): (&[Compiled], &flow::agents::Agents, &Path),
    (running, unusable_under): (&carry::Settings, UnusableUnder<'_>),
    judging: &web::settings::Judging,
) -> web::settings::StartReading {
    let programs = crate::programs();
    let reading = carry::settings::Settings::reading(text, &programs);
    let mut faults = reading.faults;
    let mut held = Vec::new();
    let mut taken = None;
    let mut unusable = Vec::new();
    if let Some(settings) = &reading.settings {
        let begun = start(settings, beside, flows);
        faults.extend(begun.faults);
        held = begun.held;
        faults.extend(carry::unmade(settings, &programs, data));
        let kept = kept_by(running, settings, judging);
        faults.extend(kept.no_table);
        taken = kept.taken;
        unusable = unusable_under(settings);
    }
    web::settings::StartReading {
        faults,
        held,
        taken,
        unusable,
    }
}

/// What keeps settings from being put in force in the engine that runs with `running`, given what it has under way.
pub(crate) struct Kept {
    /// Why no round would run under the account in use: the settings give no table of the program it was added for.
    pub no_table: Option<String>,
    /// What the settings take away from works that have not ended, in words, with those works.
    pub taken: Option<String>,
}

/// What keeps `settings` from being put in force in the engine that runs with `running`: that no table is given of the
/// program of the account in use, and what they take away from works that have not ended. The page's save and restart
/// judge a text by it before they act, and the loop's step judges it again with what the loop holds at that moment.
pub(crate) fn kept_by(running: &carry::Settings, settings: &carry::Settings, judging: &web::settings::Judging) -> Kept {
    let no_table = (judging.in_use.as_ref())
        .and_then(|in_use| account_without_table(&runnable(settings), &in_use.account, &in_use.program));
    let takes = carry::settings::takes_away(running, settings, &judging.unfinished);
    Kept {
        no_table,
        taken: (!takes.is_empty()).then(|| carry::settings::taken_words(&takes)),
    }
}

/// Why no round would run under the account in use with settings that give these programs a table: where they give none
/// of the program the account was added for.
fn account_without_table(runnable: &[String], account: &str, program: &str) -> Option<String> {
    (!runnable.iter().any(|name| name == program)).then(|| {
        format!(
            "agents.programs.{program}: the account in use, {account}, was added for {program}, which the settings give no \
             table [agents.programs.{program}]: no round would run under it; write the table, or take another \
             account as the one in use"
        )
    })
}

/// Why the carriers hold each project they hold, as the page is given it: a project whose declaration they go on with
/// has none.
fn declarations_shown(declarations: carry::projects::Declarations) -> BTreeMap<String, String> {
    (declarations.into_iter())
        .filter_map(|(name, read)| read.err().map(|why| (name, why)))
        .collect()
}

/// The directory in the data directory that holds the copies of the database.
const COPIES: &str = "backups";

/// What keeps the copies of the store in the data directory, as the settings say: on the machine alone where they give
/// no place off it, and else off it too. The two are different types of plan, since the place off the machine is a type
/// parameter of the step.
pub(crate) enum Keeping {
    Local(backup::Plan<backup::Nowhere>, backup::Disk),
    Off(backup::Plan<carry::GhOffsite>, backup::Disk),
}

/// The projects whose works' branches are kept off the machine: each on GitHub. A project on no host but the machine is
/// kept from being sent anywhere.
pub(crate) fn kept_works(projects: &BTreeMap<String, carry::settings::Project>) -> Vec<carry::KeptWorks> {
    (projects.iter())
        .filter_map(|(name, project)| carry::KeptWorks::of(name, project))
        .collect()
}

/// What keeps the copies, the place off the machine reached as the engine's GitHub App the settings name (`app`), with
/// its own directory for `gh`'s configuration, apart from the host's, and keeping these works' branches ([`kept_works`]).
pub(crate) fn keeping(
    data: &Path,
    settings: Option<&carry::settings::Backup>,
    app: Option<&carry::settings::GitHubApp>,
    works: Vec<carry::KeptWorks>,
) -> Result<Keeping, String> {
    let (store, dir) = (data.join(store::FILE), data.join(COPIES));
    let ground = backup::Disk::open(&store, &dir)?;
    let Some(b) = settings else {
        let plan = backup::Plan {
            store,
            dir,
            keep: carry::settings::KEEP,
            offsite: None,
        };
        return Ok(Keeping::Local(plan, ground));
    };
    let app = app.ok_or_else(|| {
        format!(
            "github_app: the copies are kept on GitHub, in {}, which the engine reaches as its GitHub App, and the \
             settings name none",
            b.repository
        )
    })?;
    let config = data.join("gh-backup");
    std::fs::create_dir_all(&config).map_err(|e| format!("{}: {e}", config.display()))?;
    let offsite = carry::GhOffsite::new(b, app, works, &config, Arc::new(SystemClock))?;
    let plan = backup::Plan {
        store,
        dir,
        keep: b.keep,
        offsite: Some(offsite),
    };
    Ok(Keeping::Off(plan, ground))
}

impl Keeping {
    /// What the route of the copies is told of them.
    pub(crate) fn about(&self) -> web::Copies {
        match self {
            Keeping::Local(plan, _) => web::Copies {
                store: plan.store.clone(),
                keep: plan.keep,
                off_machine: plan.configured(),
            },
            Keeping::Off(plan, _) => web::Copies {
                store: plan.store.clone(),
                keep: plan.keep,
                off_machine: plan.configured(),
            },
        }
    }

    /// Starts the one task that keeps the copies, and gives the handle that ends it, as a change of where the copies go
    /// does. It takes the time from the loop, which alone reads the clock, and tells the pages after each step that the
    /// copies may have changed.
    pub(crate) fn run(self, handle: service::Handle) -> tokio::task::AbortHandle {
        let asks = handle.clone();
        let now = move || {
            let handle = asks.clone();
            async move { handle.now().await.map_err(|_| "the engine has stopped".to_string()) }
        };
        let said = move |out: &backup::Outcome| {
            said(out);
            handle.copies_changed();
        };
        match self {
            Keeping::Local(plan, ground) => tokio::spawn(backup::keep(plan, ground, now, said)).abort_handle(),
            Keeping::Off(plan, ground) => tokio::spawn(backup::keep(plan, ground, now, said)).abort_handle(),
        }
    }
}

/// Says what a step of keeping the copies did.
fn said(out: &backup::Outcome) {
    if let Some(name) = &out.taken {
        engine_log::say!("Took a copy of the database: {name}");
    }
    for name in &out.uploaded {
        engine_log::say!("Kept the copy {name} off this machine");
    }
    for (step, why) in &out.failed {
        match step.as_str() {
            "works" => engine_log::say!("The branches of works could not be pushed to the backup repository: {why}"),
            _ => engine_log::say!("Keeping the database's copies failed at {step}: {why}"),
        }
    }
}

/// The one project of the items of an engine whose agents follow a script, which runs in no repository: named as the
/// script's file is, without its extension.
fn script_projects(with: &With) -> Projects {
    let name = match with {
        With::Script(script) => script.file_stem().map(|stem| stem.to_string_lossy().into_owned()),
        With::Settings(_) => None,
    };
    // default: the name is used only for a script, and a script path with no file stem cannot be read as a file, so
    // `read_script` refuses it before the empty name is used; for settings the value is unused.
    Projects::one(&name.unwrap_or_default())
}

/// The checkout of the project whose repository holds this directory of a flow, where one does.
fn holding(settings: &carry::Settings, shown: &Path) -> Option<PathBuf> {
    // default: none is the answer where no project's checkout holds the flow's directory (as with a script), and the
    // page says it has no checkout to read the declaration from.
    let shown = std::fs::canonicalize(shown).ok()?;
    (settings.projects.values())
        .map(|project| &project.repo)
        .find(|repo| std::fs::canonicalize(repo).is_ok_and(|repo| shown.starts_with(repo)))
        .cloned()
}

/// What a check of the settings found.
#[derive(Debug, Default)]
struct Checked {
    /// What was read of the outside, each in a line.
    found: Vec<String>,
    /// Everything wrong, in the order it was found: what keeps the engine from starting, the projects it would hold, and
    /// what could not be read of the outside.
    wrong: Vec<String>,
}

impl Checked {
    fn stopped(why: impl Into<String>) -> Checked {
        Checked {
            found: Vec::new(),
            wrong: vec![why.into()],
        }
    }
}

/// `wf-agents settings check`: what the engine would find wrong with the installation's settings, the flows and each
/// project's declaration, every fault at once, and then what it would read of the outside with this program, which no
/// installed engine has yet read. Nothing is made, changed or written in the data directory or in a project, and
/// nothing is asked of GitHub or of the agents' service but reads. Fails where anything is wrong, and where a project
/// would be held.
#[allow(clippy::print_stderr)] // the command line's own output, not the engine's log
pub fn check(data: &Path, flows: &Flows, settings: &Path, account: Option<&str>) -> ExitCode {
    let checked = checking(data, flows, settings, account);
    checked.found.iter().for_each(|line| println!("{line}"));
    checked.wrong.iter().for_each(|line| eprintln!("{line}"));
    match checked.wrong.len() {
        0 => {
            println!("nothing is wrong with the settings, the flows and the declarations, and the outside answered");
            ExitCode::SUCCESS
        }
        1 => {
            eprintln!(
                "1 fault found: the engine would not start, would hold a project, or would not reach the outside"
            );
            ExitCode::FAILURE
        }
        n => {
            eprintln!(
                "{n} faults found: the engine would not start, would hold a project, or would not reach the outside"
            );
            ExitCode::FAILURE
        }
    }
}

/// The check itself. The program's own flows are taken out into a directory made for the check, not into the data
/// directory, and it is removed with all it holds when the check ends, so that no line names a place in it. `account`
/// is the account the agents' program is asked under; where none is named, the one the data directory's store says is
/// in use.
fn checking(data: &Path, flows: &Flows, settings: &Path, account: Option<&str>) -> Checked {
    if !data.is_dir() {
        return Checked::stopped(format!(
            "{}: no such directory: the data directory is where the settings are checked against",
            data.display()
        ));
    }
    let temp = match tempfile::tempdir() {
        Ok(temp) => temp,
        Err(e) => return Checked::stopped(format!("a directory for the check cannot be made: {e}")),
    };
    let checked = checking_in(data, flows, settings, account, temp.path());
    Checked {
        found: without_temp(checked.found, temp.path()),
        wrong: without_temp(checked.wrong, temp.path()),
    }
}

/// The lines with the directory made for the check, which is gone when the owner reads them, said in words: the place
/// of the program's own flows in it as what they are, and any other place in it as the directory of the check. The
/// directory is named as it was made and as the system names it, which differ where the system keeps it behind a link.
fn without_temp(lines: Vec<String>, temp: &Path) -> Vec<String> {
    let mut roots = vec![temp.to_path_buf()];
    // default: a directory the system cannot resolve has no second name, and only the one it was made by is replaced.
    roots.extend(std::fs::canonicalize(temp).ok().filter(|real| real != temp));
    let named = |root: &Path| root.display().to_string();
    lines
        .into_iter()
        .map(|line| {
            let mut line = line;
            for root in &roots {
                let flows = format!("{}/{}", named(root), carried::TAKEN_INTO);
                line = line.replace(&flows, "the flows built into the program");
            }
            for root in &roots {
                line = line.replace(&named(root), "the temporary directory of the check");
            }
            line
        })
        .collect()
}

fn checking_in(data: &Path, flows: &Flows, settings: &Path, account: Option<&str>, temp: &Path) -> Checked {
    let dirs = match flows {
        Flows::Directories(dirs) => dirs.clone(),
        Flows::Carried => match carried::take(temp, carried::FLOWS) {
            Ok(dirs) => dirs,
            Err(why) => return Checked::stopped(why),
        },
    };
    if dirs.is_empty() {
        return Checked::stopped("no flow is given: the engine runs on at least one");
    }
    let reading = read(&dirs, &With::Settings(settings.to_path_buf()), data);
    let mut checked = Checked {
        found: Vec::new(),
        wrong: reading.faults.iter().chain(&reading.held).cloned().collect(),
    };
    // Only where every flow compiled: a flow that did not is said already, and its works are no fault of the store's.
    if reading.flows.len() == dirs.len() {
        match works_on_no_flow(data, temp, &reading.flows) {
            Ok(lines) => checked.wrong.extend(lines),
            Err(fault) => checked.wrong.push(format!(
                "{}: the works cannot be read: {fault}",
                data.join(store::FILE).display()
            )),
        }
    }
    let Some(Read::Settings(read, beside, _)) = &reading.with else {
        return checked;
    };
    let runnable = runnable(read);
    let account = match account {
        Some(name) => match account_named(data, name, temp, &runnable) {
            Named::Added(account) => Account::Named(account),
            Named::Assumed(account, why) => {
                checked.found.push(format!(
                    "agents: the credential of the account {name} is taken to be a token: {why}"
                ));
                Account::Named(account)
            }
            Named::Wrong(why) => {
                checked.wrong.push(why);
                Account::Unreadable
            }
        },
        None => match account_in_use(data, temp, &runnable) {
            Ok(Some(account)) => {
                checked.found.push(format!(
                    "agents: the account in use is {}, added for the program {}, which the rounds run with",
                    account.name, account.program
                ));
                checked
                    .wrong
                    .extend(account_without_table(&runnable, &account.name, &account.program));
                Account::Named(account)
            }
            Ok(None) => Account::NoneInUse,
            Err(why) => {
                checked.wrong.push(why);
                Account::Unreadable
            }
        },
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(e) => {
            checked.wrong.push(format!("the check cannot read the outside: {e}"));
            return checked;
        }
    };
    let looked = runtime.block_on(carry::look::look(
        read,
        &crate::programs(),
        data,
        beside,
        &reading.flows,
        carry::look::Under {
            account,
            temp,
            // The real ones: the login keychain and the look at the agents' service's host.
            tokens: None,
            network: None,
        },
    ));
    checked.found.extend(looked.found);
    checked.wrong.extend(looked.faults);
    checked
}

/// Each flow of a work of the store of the data directory that is none of `flows`, said with its first work and how many
/// there are, in one line for each flow: the engine refuses to start on a store that holds such a work, ended or not,
/// so a program that does not carry the flow of a work is one the engine cannot run on. The store is read as the
/// accounts are, without opening it to write; none where the directory holds no store yet.
fn works_on_no_flow(data: &Path, temp: &Path, flows: &[Compiled]) -> Result<Vec<String>, store::Fault> {
    let file = data.join(store::FILE);
    if !file.exists() {
        return Ok(Vec::new());
    }
    let mut lacking: std::collections::BTreeMap<String, Vec<store::WorkNumber>> = std::collections::BTreeMap::new();
    for work in Store::read_works(&file, temp)? {
        if !flows.iter().any(|flow| flow.name == work.flow) {
            lacking.entry(work.flow).or_default().push(work.number);
        }
    }
    let run = flows
        .iter()
        .map(|flow| flow.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    Ok(lacking
        .into_iter()
        .map(|(flow, works)| {
            format!(
                "{}: the flow {flow} is none of the flows the engine would run ({run}), and the store holds {} \
                 on it, the first {}: the engine does not start on a store that holds a work of a flow it does not run",
                file.display(),
                if works.len() == 1 {
                    "1 work".to_string()
                } else {
                    format!("{} works", works.len())
                },
                works[0]
            )
        })
        .collect())
}

/// The accounts the store of the data directory records, with the agents' programs `runnable`, read without opening the
/// store to write, as the program's opening would leave them where the store lacks migrations the program has (the copy
/// is made in `temp`); none where the directory holds no store yet.
fn accounts_recorded(data: &Path, temp: &Path, runnable: &[String]) -> Result<Option<driver::Accounts>, store::Fault> {
    let file = data.join(store::FILE);
    if !file.exists() {
        return Ok(None);
    }
    Ok(Some(driver::Accounts::new(
        Store::read_accounts(&file, temp)?,
        runnable,
    )))
}

/// The refusal of the store of the data directory, said in words.
fn accounts_unreadable(data: &Path, fault: &store::Fault) -> String {
    format!(
        "{}: the accounts cannot be read: {fault}",
        data.join(store::FILE).display()
    )
}

/// The account the check is asked under by its name, with what its credential is as the store of the data directory says.
#[derive(Debug, PartialEq, Eq)]
enum Named {
    /// An account the store says was added and not removed.
    Added(service::Account),
    /// An account of which the store says nothing, with why: the directory holds no store, so its credential is taken
    /// to be a token.
    Assumed(service::Account, String),
    /// No account of the name is added, or the store that says so cannot be read, said in words.
    Wrong(String),
}

/// The account of this name, as the store of the data directory says it was added.
fn account_named(data: &Path, name: &str, temp: &Path, runnable: &[String]) -> Named {
    named(data, name, runnable.first(), accounts_recorded(data, temp, runnable))
}

/// The account of this name, as what was read of the store of the data directory says: one added for any agents'
/// program, with that program. Where the directory holds no store, the account is taken to be a token of `assumed`, the
/// program the settings give a table of first; where there is none, it is wrong.
fn named(
    data: &Path,
    name: &str,
    assumed: Option<&String>,
    recorded: Result<Option<driver::Accounts>, store::Fault>,
) -> Named {
    match recorded {
        Ok(Some(accounts)) => match accounts.live().into_iter().find(|live| live.name == name) {
            Some(live) => Named::Added(service::Account {
                name: name.to_string(),
                kind: live.kind,
                program: live.program,
                addition: None,
            }),
            None => Named::Wrong(format!(
                "{}: no account named {name} is added: the check is asked under an account the store says was added \
                 and not removed",
                data.join(store::FILE).display()
            )),
        },
        Ok(None) => match assumed {
            Some(program) => Named::Assumed(
                service::Account {
                    name: name.to_string(),
                    kind: store::AccountKind::Token,
                    program: program.clone(),
                    addition: None,
                },
                "the data directory holds no store that says what it was added as".to_string(),
            ),
            None => Named::Wrong(format!(
                "{}: the settings give no agents' program a table, so no account is added",
                data.join(store::FILE).display()
            )),
        },
        Err(fault) => Named::Wrong(accounts_unreadable(data, &fault)),
    }
}

/// The account the agents run under as the store of the data directory says, with what its credential is; none where
/// the directory holds no store yet or none is in use.
fn account_in_use(data: &Path, temp: &Path, runnable: &[String]) -> Result<Option<service::Account>, String> {
    in_use(data, accounts_recorded(data, temp, runnable))
}

/// The account the agents run under, as what was read of the store of the data directory says.
fn in_use(
    data: &Path,
    recorded: Result<Option<driver::Accounts>, store::Fault>,
) -> Result<Option<service::Account>, String> {
    let recorded = recorded.map_err(|fault| accounts_unreadable(data, &fault))?;
    let Some(accounts) = recorded else {
        return Ok(None);
    };
    let Some(name) = accounts.in_use() else {
        return Ok(None);
    };
    // An account in use was added, and the store keeps what its credential is, and the program it was added for, on the
    // record that added it.
    Ok(accounts
        .kind_of(name)
        .zip(accounts.in_use_program())
        .map(|(kind, program)| service::Account {
            name: name.to_string(),
            kind,
            program: program.to_string(),
            addition: None,
        }))
}

/// The levels of the items of an engine whose agents follow a script, which run on no model: one, `1`, at which every
/// item is added.
fn script_levels() -> Levels {
    Levels::one("1", "The one level of an engine whose agents follow a script")
}

/// Holds the data directory, and only then takes the program's flows out into it: the files a running engine reads are
/// never changed by one that is refused. Gives the hold and the directory of each flow the files carry.
fn take_program_flows(data: &Path, files: &[(&str, &[u8])]) -> Result<(File, Vec<PathBuf>), String> {
    let held = hold(data)?;
    let dirs = carried::take(data, files)?;
    Ok((held, dirs))
}

/// Holds the data directory for as long as the process runs: an exclusive lock of the system's on a file in it, taken
/// without waiting (`flock` where the system is Unix). The system lets go of it when the file is closed, which it is
/// when the process ends however it ends, killed or failed as much as stopped; a file made to say an engine runs, and
/// taken away when it stops, would outlive a process that was killed and keep the next one out for nothing. The file
/// is left in the directory: its lock, not the file, says that an engine runs.
pub(crate) fn hold(data: &Path) -> Result<File, String> {
    let file = lock_file(data)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(format!(
            "{}: an engine already runs on this data directory, and only one may",
            data.display()
        )),
        Err(TryLockError::Error(e)) => Err(format!(
            "{}: the data directory cannot be held: {e}",
            data.join(HELD).display()
        )),
    }
}

/// The file whose lock says that an engine runs on the data directory, opened, and made where it is not there. Whoever
/// takes its lock, without waiting or waiting, holds the directory.
pub(crate) fn lock_file(data: &Path) -> Result<File, String> {
    let path = data.join(HELD);
    (OpenOptions::new().create(true).truncate(false).write(true).open(&path))
        .map_err(|e| format!("{}: the data directory cannot be held: {e}", path.display()))
}

/// Why the directory cannot be run in, where it cannot: it is no directory, it holds a store and `--new` asks for one,
/// or it holds none and `--new` is not given. Nothing is made in it either way.
fn directory_refusal(data: &Path, new: bool) -> Option<String> {
    if !data.is_dir() {
        return Some(format!(
            "{}: no such directory: the data directory is made before the engine runs in it",
            data.display()
        ));
    }
    let store = data.join(store::FILE);
    match (store.exists(), new) {
        (true, true) => Some(format!(
            "{}: the data directory holds a store already: start the engine without --new",
            data.display()
        )),
        (false, false) => Some(format!(
            "{}: the directory holds no store, and no engine makes one in a directory it was not told is new: start the \
             engine with --new to make the data directory's store here",
            data.display()
        )),
        _ => None,
    }
}

/// What reading the flows and what carries the works out gave: every fault found, and what was read.
struct Reading {
    /// The flows that compiled.
    flows: Vec<Compiled>,
    /// What carries the works out, read; none where it could not be, as a settings file that does not fit the settings'
    /// shape. It is there beside faults of its values, so that the rest is checked in the same pass.
    with: Option<Read>,
    /// Everything that keeps the engine from starting, in the order it was found, each said with where it is.
    faults: Vec<String>,
    /// The projects the engine holds back, each said with its key and why: the engine starts without their works.
    held: Vec<String>,
}

impl Reading {
    /// What the engine starts with: the flows and what carries the works out, where nothing is wrong.
    fn ready(self) -> Option<(Vec<Compiled>, Read)> {
        match self.with {
            Some(with) if self.faults.is_empty() => Some((self.flows, with)),
            _ => None,
        }
    }
}

/// The flows compiled and what carries the works out, checked against them, every fault said at once. A script is
/// checked only against flows that all compiled, so that it is not told of a flow missing for that. The settings are
/// checked against the data directory `data` as far as that is read, never changing it.
fn read(dirs: &[PathBuf], with: &With, data: &Path) -> Reading {
    let mut faults = Vec::new();
    let mut held = Vec::new();
    let mut flows = Vec::new();
    let mut parsed = Parsed::default();
    let waits_file = flow::waits_file();
    let mut waits_faults = BTreeSet::new();
    for dir in dirs {
        let source = match flow::read(dir) {
            Ok(source) => source,
            Err(e) => {
                faults.push(format!("{}: {e}", dir.display()));
                continue;
            }
        };
        // What is beside the flows is read from the files the source holds, once for the flows that hold the same, and
        // kept for the start's checks of it ([`beside`]).
        let words = parsed.of_source(dir, &source);
        // default: where what is beside the flows cannot be read there are no reserved names, as `crate::has` says, and
        // the start says why, naming the same files.
        match flow::compile(&source, &crate::has(words.and_then(|words| words.as_ref().ok()))) {
            Ok(compiled) => flows.push(compiled),
            Err(found) => {
                // default: if the shared directory cannot be named, use the path from the flow that read the file.
                let root = holder(dir).ok();
                for mut fault in found {
                    if fault.file == waits_file
                        && let Some(root) = &root
                    {
                        fault.file = root
                            .join(flow::agents::AGENTS_DIR)
                            .join(flow::agents::WAITS_FILE)
                            .display()
                            .to_string();
                        let line = crate::line(&fault);
                        if waits_faults.insert(line.clone()) {
                            faults.push(line);
                        }
                    } else {
                        faults.push(format!("{}/{}", dir.display(), crate::line(&fault)));
                    }
                }
            }
        }
    }
    let compiled_all = faults.is_empty();
    // The engine keeps its flows, and the page finds them, by their names: a name given twice would leave one of them
    // unused.
    for (at, flow) in flows.iter().enumerate() {
        if flows[..at].iter().any(|earlier| earlier.name == flow.name) {
            faults.push(format!(
                "{}: two of the flows given have this name, and the engine keeps its flows by their names",
                flow.name
            ));
        }
    }
    // What the driver and the watch of main write of a flow, whatever carries its works out, checked once the flows
    // compiled: a text they fill that the flow does not give would be written empty.
    faults.extend((flows.iter()).flat_map(|flow| [driver::faults(flow), carry::main_faults(flow)].concat()));
    let read = match with {
        With::Script(script) => read_script(script, &flows, compiled_all, &mut faults).map(Read::Script),
        With::Settings(file) => {
            let programs = crate::programs();
            let settings = carry::settings::Settings::load_reading(file, &programs);
            let settings_text = settings.text;
            let beside = beside(dirs, &flows, &mut parsed);
            faults.extend(settings.faults);
            match (settings.settings, settings_text, beside) {
                (Some(settings), Some(text), Ok(beside)) => {
                    // What the real acts need of a flow and of their words, checked once the flows compiled; what the
                    // system prompts of its lines are made of, its texts' settings with their values and its places
                    // filled. A project whose declaration cannot be used is no fault of the engine's: it is held, and
                    // each is said.
                    let start = start(&settings, &beside, &flows);
                    faults.extend(start.faults);
                    held.extend(start.held);
                    // What the start after this finds and this does not look at, the settings' files outside the
                    // flows and declarations: the GitHub App's key and the agents' program's directory.
                    faults.extend(carry::unmade(&settings, &programs, data));
                    Some(Read::Settings(Box::new(settings), Box::new(beside), text))
                }
                (_, _, beside) => {
                    faults.extend(beside.err());
                    None
                }
            }
        }
    };
    Reading {
        flows,
        with: read,
        faults,
        held,
    }
}

/// What the start finds wrong with what carries the works out, and what it holds back.
struct Start {
    /// What keeps the engine from starting, every fault at once.
    faults: Vec<String>,
    /// What keeps a project's works from being carried out, each said with the project's key: the project is held, its
    /// works are paused with the reason, and the other projects go on.
    held: Vec<String>,
}

/// What keeps the real carriers from carrying out the flows, every fault at once: what the acts need of a flow and of
/// their words beside the flows; what every agent is refused whatever its project, beside the flows, and the command of
/// each program the installation names ([`carry::permissions::faults`]), and the variables the installation keeps for the agents
/// where the flows give them ([`carry::cli::kept_faults`]), the same for every project and said once; what the texts
/// sent to the agents name and hold where it is the flows', the same for every project; and two projects in one
/// repository, each said with the projects' keys. Of each project, what is wrong with its declaration on its main, with the files it names, its heavy
/// commands and the commands its host needs of it, is no fault of the engine's but holds that project alone
/// ([`carry::projects::declared`]): each held project is listed with why.
fn start(settings: &carry::Settings, beside: &flow::agents::Agents, flows: &[Compiled]) -> Start {
    let mut faults: Vec<String> = (flows.iter())
        .flat_map(|flow| carry::faults(flow, &beside.acts.check.values))
        .collect();
    let words = carry::word_faults(&beside.acts.check).into_iter();
    faults.extend(words.map(|fault| format!("{}/{fault}", beside.root.display())));
    let commands: Vec<(String, String)> = (settings.agents.programs.iter())
        .map(|(name, program)| (name.clone(), program.command.clone()))
        .collect();
    faults.extend(carry::permissions::faults(beside, &commands));
    faults.extend(carry::cli::kept_faults(
        &settings.agents.env,
        &beside.refused.environment,
    ));
    let (declared, wrong) = carry::projects::declared(settings, &crate::programs(), beside, flows);
    faults.extend(wrong);
    let held = (declared.iter())
        .filter_map(|(name, declared)| {
            let why = declared.as_ref().err()?;
            Some(format!(
                "projects.{name}: held, its works are paused until the engine is started with its declaration mended: \
                 {why}"
            ))
        })
        .collect();
    Start { faults, held }
}

/// The directory that holds a flow's directory, which has `agents/` beside the flows, as the file system names it; or why
/// it cannot be named.
fn holder(dir: &Path) -> Result<PathBuf, String> {
    let dir = std::fs::canonicalize(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    (dir.parent().map(Path::to_path_buf)).ok_or_else(|| format!("{}: no directory holds it", dir.display()))
}

/// What is written beside the flows, as the files a flow was read with say it, read once for each distinct set of files
/// beside a directory: the flows of one directory hold one set, so the engine reads it once at its start, and the
/// names its flows are compiled against and what the start checks of the words are of the same read.
#[derive(Default)]
struct Parsed(Vec<(PathBuf, flow::agents::Held, Result<flow::agents::Agents, String>)>);

impl Parsed {
    /// What the files `source` holds say is beside the flows, read on the first ask for them; none where the directory
    /// that holds the flow's directory cannot be named, which [`beside`] says.
    fn of_source(&mut self, dir: &Path, source: &Source) -> Option<&Result<flow::agents::Agents, String>> {
        // default: a directory that cannot be named has no words to read, and `beside` says why.
        let root = holder(dir).ok()?;
        Some(self.of(root, flow::agents::held_in(&source.files)))
    }

    /// What the files `held`, read beside `root`, say is beside the flows.
    fn of(&mut self, root: PathBuf, held: flow::agents::Held) -> &Result<flow::agents::Agents, String> {
        let at = match self.0.iter().position(|(at, kept, _)| *at == root && *kept == held) {
            Some(at) => at,
            None => {
                let words = flow::agents::from_files(&root, &held);
                self.0.push((root, held, words));
                self.0.len() - 1
            }
        };
        &self.0[at].2
    }
}

/// What is written beside the flows, with the form of return of each line of each flow that compiled made of it; or why it
/// cannot be: the flows are not all in one directory, what is beside them cannot be read, differs between the flows, or a
/// line's form cannot be made of it. Every flow is beside the one directory: what every flow shares is written once,
/// beside them all. It is the read of the files the flows were compiled from, which each flow's version keeps, so that
/// what the engine says is what the versions hold, made by `parsed` when the flows were compiled and not again; where
/// no flow compiled, it is read from the directory.
fn beside(dirs: &[PathBuf], flows: &[Compiled], parsed: &mut Parsed) -> Result<flow::agents::Agents, String> {
    let mut roots = Vec::new();
    for dir in dirs {
        let root = holder(dir)?;
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
    let [root] = roots.as_slice() else {
        return Err(format!(
            "the flows are in more than one directory ({}): every flow is beside the files they share",
            (roots.iter())
                .map(|r| r.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    };
    let beside = match flows.split_first() {
        Some((first, rest)) => {
            let held = flow::agents::held_of(&first.files);
            if let Some(other) = rest.iter().find(|other| flow::agents::held_of(&other.files) != held) {
                return Err(format!(
                    "the flows {} and {} were read with different files beside them, which every flow shares",
                    first.name, other.name
                ));
            }
            parsed.of(root.clone(), held).clone()?
        }
        // default: no flow compiled, so there are no files of a flow to read it from; what is beside the flows is read
        // from the directory, and the flows' own faults are said.
        None => flow::agents::read(root)?,
    };
    for compiled in flows {
        for line in compiled.lines.keys() {
            flow::form::form(compiled, &beside, line)?;
        }
    }
    Ok(beside)
}

/// The script, checked against the flows where they all compiled; or none, having said why it cannot be read.
fn read_script(script: &Path, flows: &[Compiled], compiled_all: bool, faults: &mut Vec<String>) -> Option<Script> {
    match std::fs::read_to_string(script)
        .map_err(|e| e.to_string())
        .and_then(|t| Script::read(&t))
    {
        Ok(read) if !compiled_all => Some(read),
        Ok(read) => {
            faults.extend(
                read.check(flows)
                    .into_iter()
                    .map(|fault| format!("{}: {fault}", script.display())),
            );
            Some(read)
        }
        Err(e) => {
            faults.push(format!("{}: {e}", script.display()));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use store::Storage;
    use test_support::without_tables;

    use super::*;

    /// A check of the settings that finds nothing wrong: the tests that read the page's settings are of what it reads.
    fn no_start_check() -> web::settings::StartCheck {
        Box::new(|_, _| web::settings::StartReading::default())
    }

    /// Puts nothing in force: the tests that read the page's settings are of what it reads.
    fn no_apply() -> web::settings::Apply {
        Box::new(|_| Box::pin(async { Err("the test puts nothing in force".to_string()) }))
    }

    /// The page's settings as these tests give them: the file, and the settings it holds as the engine runs with them.
    fn page_install(file: PathBuf, settings: &carry::Settings) -> web::settings::Install {
        let running = Swap::new(serde_json::to_value(settings).expect("the settings are shown"));
        installed(
            (file, no_start_check(), no_apply(), Box::new(BTreeMap::new)),
            running,
            Vec::new(),
        )
    }

    #[test]
    fn a_second_engine_leaves_the_flows_of_the_first_as_they_are() {
        let data = tempfile::tempdir().unwrap();
        let flows = data.path().join("flows");
        std::fs::create_dir_all(flows.join("alpha")).unwrap();
        std::fs::write(flows.join("alpha/kept.toml"), "kept").unwrap();
        let files: [(&str, &[u8]); 1] = [("alpha/flow.toml", b"new")];
        let first = hold(data.path()).unwrap();
        let said = take_program_flows(data.path(), &files).unwrap_err();
        assert!(said.contains("an engine already runs on this data directory"), "{said}");
        assert!(
            flows.join("alpha/kept.toml").exists(),
            "a start that was refused took the flows out all the same"
        );
        assert_eq!(std::fs::read_to_string(flows.join("alpha/kept.toml")).unwrap(), "kept");
        assert!(!flows.join("alpha/flow.toml").exists());
        assert!(!data.path().join("flows.new").exists());
        // Once the first has gone, the same call takes the files out in place of the old.
        drop(first);
        let (_held, dirs) = take_program_flows(data.path(), &files).unwrap();
        assert_eq!(dirs, [flows.join("alpha")]);
        assert_eq!(std::fs::read_to_string(flows.join("alpha/flow.toml")).unwrap(), "new");
        assert!(!flows.join("alpha/kept.toml").exists());
    }

    // The lines the page says run above their item's level are those of the flows the program carries: each line that
    // asks for levels above, once, by its name as its file writes it. Fails where a line is missing, named otherwise or
    // given twice.
    #[test]
    fn the_lines_that_run_above_their_item_are_those_of_the_flows_the_program_carries() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = carried::take(temp.path(), carried::FLOWS).unwrap();
        let flows: Vec<Compiled> = dirs
            .iter()
            .map(|dir| {
                let source = flow::read(dir).unwrap();
                flow::compile(&source, &has(dir, &source)).unwrap()
            })
            .collect();
        let mut raised: Vec<(String, u32)> = raised_lines(&flows).into_iter().map(|r| (r.line, r.above)).collect();
        raised.sort();
        assert_eq!(
            raised,
            [
                ("deep_researcher".to_string(), 1),
                ("plan_reviewer".to_string(), 1),
                ("study".to_string(), 1),
            ]
        );
    }

    #[test]
    fn the_server_of_the_pages_runs_while_the_loop_holds_its_thread() {
        // As `run` builds it: on one thread, what the loop takes holds that thread until it is done.
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let (ran, heard) = std::sync::mpsc::channel();
        let ended = runtime.block_on(loop_and_server(
            // The loop takes one thing, which holds its thread until the server says it ran, at most ten seconds.
            async move { heard.recv_timeout(std::time::Duration::from_secs(10)).is_ok() },
            // Not at the first poll, which the loop's thread could give it before the loop takes its thing.
            async move {
                tokio::task::yield_now().await;
                let _ = ran.send(());
                std::future::pending::<std::io::Result<()>>().await
            },
            |_| {},
        ));
        assert!(
            matches!(ended, Ended::Loop(true)),
            "the server did not run while the loop held its thread: {ended:?}"
        );
    }

    // Where the server of the pages ends first, the loop is told why, through the way the launch is ended, and is waited
    // for, so that how the launch ended is kept before the process ends; what is given is that the server ended. Fails
    // where the loop is not told, is not waited for, or the end given is the loop's.
    #[test]
    fn a_server_that_ends_first_is_told_to_the_loop_which_is_waited_for_before_the_end_is_given() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let told = Arc::new(std::sync::Mutex::new(None::<String>));
        let looped = Arc::new(AtomicBool::new(false));
        let (loop_told, loop_looped, tells) = (told.clone(), looped.clone(), told.clone());
        let ended = runtime.block_on(loop_and_server(
            // The loop ends only once it was told, and notes that it ended.
            async move {
                while loop_told.lock().unwrap().is_none() {
                    tokio::task::yield_now().await;
                }
                loop_looped.store(true, Ordering::SeqCst);
            },
            async { Ok(()) },
            move |why| *tells.lock().unwrap() = Some(why.to_string()),
        ));
        assert!(matches!(&ended, Ended::Server(why) if why == "it ended"), "{ended:?}");
        assert_eq!(told.lock().unwrap().as_deref(), Some("it ended"));
        assert!(looped.load(Ordering::SeqCst), "the loop was not waited for");
    }

    // The first signal is given to the engine's way of ending the launch, and a second, which comes where the loop has not
    // stopped, ends the program with the status a program ended by it has: the loop may be held in one long call or have
    // failed and not returned, and takes no message then. Fails where the second is not taken, which leaves a program
    // whose loop takes nothing with nothing that ends it, or where the first is taken for the second.
    #[test]
    fn a_second_signal_ends_the_program_where_the_loop_did_not_stop_for_the_first() {
        use rustix::process::{Signal, getpid, kill_process};
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let (first, first_said) = std::sync::mpsc::channel();
        let (again, again_said) = std::sync::mpsc::channel();
        let signals = {
            let _entered = runtime.enter();
            Signals::new().unwrap()
        };
        runtime.spawn(end_on_signals(
            signals,
            move |name| first.send(name).unwrap(),
            move |name, status| again.send((name, status)).unwrap(),
        ));
        let wait = std::time::Duration::from_secs(10);
        kill_process(getpid(), Signal::TERM).unwrap();
        assert_eq!(first_said.recv_timeout(wait), Ok("TERM"));
        assert!(
            again_said.try_recv().is_err(),
            "the first signal was taken for the second"
        );
        kill_process(getpid(), Signal::INT).unwrap();
        assert_eq!(again_said.recv_timeout(wait), Ok(("INT", 130)));
    }

    /// The directory that holds the repository's flows.
    fn flows() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../flow")
    }

    /// The engineer's flow as the repository defines it, compiled as `wf-agents run` compiles it.
    fn engineer() -> Compiled {
        let dir = flows().join("engineer");
        let source = flow::read(&dir).expect("the flow is read");
        flow::compile(&source, &has(&dir, &source)).expect("the flow compiles")
    }

    #[test]
    fn a_session_notice_needs_architect_words_only_when_the_installation_declares_the_control() {
        let temp = tempfile::tempdir().expect("a place for the flows");
        let dirs = carried::take(temp.path(), carried::FLOWS).expect("the carried flows");
        let dir = dirs
            .iter()
            .find(|dir| dir.ends_with("architect"))
            .expect("the architect flow");
        let beside = dir.parent().expect("the shared flow files");
        let without = |path: &str, key: &str| {
            let file = beside.join(path);
            let text = std::fs::read_to_string(&file).expect("the file is read");
            let prefix = format!("{key} = ");
            let line = text
                .lines()
                .find(|line| line.starts_with(&prefix))
                .expect("the key is present");
            std::fs::write(file, text.replace(line, "")).expect("the file is changed");
        };
        without("data/session.toml", "architect");
        let compile = || {
            let source = flow::read(dir).expect("the flow is read");
            flow::compile(&source, &has(dir, &source))
        };
        let needs_notice = |faults: &[flow::Fault]| {
            faults.iter().any(|fault| {
                matches!(
                    &fault.what,
                    flow::FaultKind::MissingText { source, keys, .. }
                        if source == "session" && keys.iter().any(|key| key == "architect")
                )
            })
        };
        let faults = compile().expect_err("the declared control needs its notice");
        assert!(needs_notice(&faults), "{faults:?}");

        #[cfg(unix)]
        {
            // The link's parent has no tools. The linked flow has the control and lacks its notice.
            let link = temp.path().join("linked-architect");
            std::os::unix::fs::symlink(dir, &link).expect("the architect flow is linked");
            let dirs = std::slice::from_ref(&link);
            let script = temp.path().join("script.toml");
            std::fs::write(&script, "[took]\nms = 0\n").expect("the script is written");
            let startup = read(dirs, &With::Script(script), temp.path());
            let listed = crate::offered(dirs).expect("the page offers the definition");
            let page = &listed.0[0];
            let source = (page.shown)().expect("the page reads the definition");
            let page_faults = flow::compile(&source, &(page.has)(&source)).err();
            let checked = crate::check(&link);
            let notice_fault = crate::line(
                faults
                    .iter()
                    .find(|fault| needs_notice(std::slice::from_ref(fault)))
                    .unwrap(),
            );
            assert_eq!(
                (
                    startup.faults,
                    checked,
                    page.name.as_str(),
                    page_faults.as_deref().is_some_and(needs_notice),
                ),
                (
                    vec![format!("{}/{notice_fault}", link.display())],
                    ExitCode::FAILURE,
                    "linked-architect",
                    true,
                )
            );
        }

        without("agents/tools/act.toml", "new_session");
        compile().expect("an earlier definition need not give that notice");
    }

    /// Runs git in the directory, which must pass.
    fn git(dir: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// The repository's own declaration, `wf-agents.toml`, less its table of nightly workflows, which a project hosted
    /// in its local repository cannot have (it has no schedule to read), with the command that checks the sample's
    /// project appended, which is hosted in its local repository.
    fn declaration() -> String {
        let text = std::fs::read_to_string(flows().join("../wf-agents.toml")).expect("the declaration is read");
        let own = without_tables(&text, &["[ci.nightly]"]);
        format!("{own}\n[local]\ncheck = \"./test.sh\"\n")
    }

    /// A repository whose main holds the files the declaration names, and the declaration where one is given.
    fn repository(repo: &Path, declaration: Option<&str>) {
        std::fs::create_dir_all(repo.join("design")).unwrap();
        git(repo, &["init", "-q", "-b", "main"]);
        for (key, value) in [
            ("user.name", "Tester"),
            ("user.email", "tester@example.com"),
            ("commit.gpgsign", "false"),
        ] {
            git(repo, &["config", key, value]);
        }
        for path in ["AGENTS.md", "design/constitution.md"] {
            std::fs::write(repo.join(path), "Some text.\n").unwrap();
        }
        if let Some(declaration) = declaration {
            std::fs::write(repo.join(flow::agents::DECLARATION), declaration).unwrap();
        }
        git(repo, &["add", "."]);
        git(repo, &["commit", "-q", "-m", "Files"]);
    }

    /// The sample installation's settings.
    const SAMPLE: &str = include_str!("../../carry/install.sample.toml");

    /// The sample's settings, on a repository of their own whose main holds the files its declaration names, and the
    /// declaration at its root.
    fn settings(dir: &Path) -> carry::Settings {
        let mut settings = carry::Settings::read(SAMPLE, &crate::programs()).expect("it reads");
        let repo = dir.join("repo");
        repository(&repo, Some(&declaration()));
        settings.projects.get_mut("example").expect("the sample's project").repo = repo;
        settings
    }

    /// The settings with the project `name` added, hosted in its local repository or on GitHub, in a repository of its
    /// own that holds the declaration where one is given.
    fn with_project(settings: &mut carry::Settings, dir: &Path, name: &str, declaration: Option<&str>, github: bool) {
        let mut project = if github {
            let table = format!(
                "\n[projects.{name}]\nrepo = \"/the/repository\"\nmain = \"main\"\nslots = 1\n\n\
                 [projects.{name}.github]\nrepository = \"owner/{name}\"\n\n\
                 [github_app]\napp_id = 1\ninstallation_id = 2\nprivate_key = \"/the/app.private-key.pem\"\n"
            );
            carry::Settings::read(&format!("{SAMPLE}{table}"), &crate::programs())
                .expect("it reads")
                .projects[name]
                .clone()
        } else {
            settings.projects["example"].clone()
        };
        project.repo = dir.join(name);
        repository(&project.repo, declaration);
        // A project on GitHub branches from the main its host last gave, which is a reference of the remote's.
        if let Some(github) = &project.github {
            let kept = format!("refs/remotes/{}/{}", github.remote, project.main);
            git(&project.repo, &["update-ref", &kept, "refs/heads/main"]);
        }
        settings.projects.insert(name.to_string(), project);
    }

    // Only the works of a project on GitHub are kept off the machine: one on no host but the machine is sent nowhere.
    // Fails where the branches of a local project are pushed to the backup repository. Milliseconds.
    #[test]
    fn only_the_works_of_a_project_on_github_are_kept_off_the_machine() {
        let dir = tempfile::tempdir().expect("a directory");
        let mut settings = settings(dir.path());
        with_project(&mut settings, dir.path(), "hosted", None, true);
        with_project(&mut settings, dir.path(), "local", None, false);
        let hosted = carry::KeptWorks::of("hosted", &settings.projects["hosted"]).expect("on GitHub");
        assert_eq!(super::kept_works(&settings.projects), [hosted]);
    }

    /// The sample's settings as a file in `dir`, its project on a repository of its own whose main holds the declaration,
    /// with a second project, `lacking`, on one that holds none, with `edit` applied to the text: the engine's data
    /// directory is `dir/data`. Gives the path of the file and of the data directory.
    fn installation(dir: &Path, edit: impl Fn(String) -> String) -> (PathBuf, PathBuf) {
        let (example, lacking) = (dir.join("example"), dir.join("lacking"));
        repository(&example, Some(&declaration()));
        repository(&lacking, None);
        let text = SAMPLE.replace("/path/to/the/repository", &example.display().to_string());
        let text = format!(
            "{}\n[projects.lacking]\nrepo = \"{}\"\nmain = \"main\"\nslots = 1\n",
            edit(text),
            lacking.display()
        );
        let file = dir.join("install.toml");
        std::fs::write(&file, text).unwrap();
        let data = dir.join("data");
        std::fs::create_dir(&data).unwrap();
        (file, data)
    }

    // A settings file that still names `agents.program`, with a project that is held, is said and does not stop the read:
    // nothing after the settings' values is reached for the key the settings do not have. Fails with a panic where a step
    // of the read takes the program the key names.
    #[test]
    fn agents_program_is_said_beside_a_held_project_and_stops_nothing() {
        let dir = tempfile::tempdir().expect("a directory");
        let (file, data) = installation(dir.path(), |text| {
            text.replace("highest_level = \"4\"", "highest_level = \"4\"\nprogram = \"claude\"")
        });
        let read = read(&[flows().join("engineer")], &With::Settings(file), &data);
        assert!(
            read.faults
                .iter()
                .any(|fault| fault
                    .contains("agents.program: a round runs with the program of the account it runs under")),
            "{:?}",
            read.faults
        );
        assert_eq!(read.held.len(), 1, "{:?}", read.held);
    }

    // The text a start keeps of the settings is the file as the engine read it, a comment of it too, so that what the engine
    // ran on is known after the file is changed by hand and never committed. Fails where the text kept is the settings
    // written again, or none, or where the launch does not name the agents' programs the settings give a table of.
    #[test]
    fn the_settings_text_a_start_keeps_is_the_file_as_it_was_read() {
        let dir = tempfile::tempdir().expect("a directory");
        let (file, data) = installation(dir.path(), |text| format!("# changed by hand\n{text}"));
        let written = std::fs::read_to_string(&file).unwrap();
        let read = read(&[flows().join("engineer")], &With::Settings(file), &data);
        let Some(with) = read.with else {
            panic!("the settings were not read: {:?}", read.faults)
        };
        let launch = with.launch();
        assert_eq!(launch.settings.as_deref(), Some(written.as_str()));
        assert!(
            (launch.settings.as_deref()).is_some_and(|text| text.starts_with("# changed by hand\n")),
            "{launch:?}"
        );
        assert_eq!(launch.program, crate::VERSION);
        assert_eq!(
            launch.agents_programs,
            ["claude"],
            "the program the sample's settings give a table of"
        );
    }

    // An engine that runs on a script reads no settings, so its launch is kept with none, which is told from a launch
    // that read an empty file. Fails where a launch with no settings keeps an empty text.
    #[test]
    fn a_launch_of_an_engine_on_a_script_is_kept_with_no_settings() {
        let script = Script::read("[took]\nms = 0\n").expect("the script reads");
        assert_eq!(
            Read::Script(script).launch(),
            driver::Launch::new(crate::VERSION, &[SCRIPTED_PROGRAM])
        );
    }

    /// Every file and directory under `dir`, by its path from `dir`, with its size and the time it was changed: what a
    /// directory holds, to see that a read left it as it was.
    fn held_by(dir: &Path) -> Vec<(String, u64, std::time::SystemTime)> {
        let mut held = Vec::new();
        let mut open = vec![dir.to_path_buf()];
        while let Some(at) = open.pop() {
            for entry in std::fs::read_dir(&at).unwrap() {
                let path = entry.unwrap().path();
                let meta = std::fs::metadata(&path).unwrap();
                if meta.is_dir() {
                    open.push(path.clone());
                }
                let name = path.strip_prefix(dir).unwrap().display().to_string();
                held.push((name, meta.len(), meta.modified().unwrap()));
            }
        }
        held.sort();
        held
    }

    // The settings that are right, on projects whose declarations are, are read with no fault and nothing held, and the
    // engine is ready to start on them; and they say nothing wrong of themselves to the check: what it says is wrong is of
    // the outside alone, which a data directory with no account in use cannot be read against, and that is said with
    // why. Its flows are the program's own, taken out into a directory of the check's, and the data directory is as it was
    // after the read and the check. Fails where a fault of the settings, the flows or a declaration is said of right ones,
    // where the engine is not ready on them, where the program's flows are taken out into the data directory, or where
    // either writes to it.
    #[test]
    fn settings_that_are_right_say_nothing_wrong_but_what_of_the_outside_cannot_be_read_and_write_nothing() {
        let dir = tempfile::tempdir().expect("a directory");
        let (file, data) = installation(dir.path(), |text| text);
        // The second project has its declaration too.
        let lacking = dir.path().join("lacking");
        std::fs::write(lacking.join(flow::agents::DECLARATION), declaration()).unwrap();
        git(&lacking, &["add", "."]);
        git(&lacking, &["commit", "-q", "-m", "Declaration"]);
        let before = held_by(&data);
        let read = read(&[flows().join("engineer")], &With::Settings(file.clone()), &data);
        assert_eq!(read.faults, Vec::<String>::new());
        assert_eq!(read.held, Vec::<String>::new());
        assert!(read.ready().is_some());
        let checked = checking(&data, &Flows::Carried, &file, None);
        assert!(
            checked.wrong.iter().all(|line| line.starts_with("agents: ")),
            "{:?}",
            checked.wrong
        );
        assert_eq!(checked.wrong.len(), 1, "{:?}", checked.wrong);
        assert!(
            checked.wrong[0].starts_with("agents: under no account: "),
            "{:?}",
            checked.wrong
        );
        assert_eq!(
            held_by(&data),
            before,
            "the read or the check changed the data directory"
        );
        assert!(!data.join("flows").exists());
    }

    // What is wrong with the settings' values does not hide a project held for its declaration, nor the other way round:
    // both are said by one read, with the settings read beside their fault and the engine not ready to start; and the
    // check says them with what cannot be read of the outside, each with where it is, and is then no success. Fails where
    // one of them stops the others from being said, where the settings are not read for a fault of their values, or
    // where the engine is ready to start on a fault.
    #[test]
    fn a_fault_of_the_settings_and_a_held_project_are_said_by_one_read_and_with_the_outside_by_one_check() {
        let dir = tempfile::tempdir().expect("a directory");
        let (file, data) = installation(dir.path(), |text| text.replace("slots = 2\n", ""));
        let dirs = vec![flows().join("engineer")];
        let read = read(&dirs, &With::Settings(file.clone()), &data);
        assert!(
            read.faults
                .iter()
                .any(|fault| fault.contains("projects.example.slots: missing.")),
            "{:?}",
            read.faults
        );
        assert_eq!(read.held.len(), 1, "{:?}", read.held);
        assert!(read.held[0].starts_with("projects.lacking: held"), "{:?}", read.held);
        assert!(read.with.is_some(), "the settings are read beside their faults");
        assert!(read.ready().is_none(), "the engine does not start with a fault");
        let checked = checking(&data, &Flows::Directories(dirs), &file, None);
        let said = checked.wrong.join("\n");
        assert!(said.contains("projects.example.slots: missing."), "{said}");
        assert!(said.contains("projects.lacking: held"), "{said}");
        assert!(said.contains("agents: under no account: "), "{said}");
        assert_eq!(checked.wrong.len(), 3, "{said}");
    }

    #[test]
    fn startup_reports_a_misspelled_refusal_once_for_shared_files() {
        let dir = tempfile::tempdir().expect("a directory");
        let files: Vec<_> = carried::FLOWS
            .iter()
            .copied()
            .filter(|(path, _)| {
                ["agents/", "data/", "deliver/", "engineer/"]
                    .iter()
                    .any(|prefix| path.starts_with(prefix))
            })
            .collect();
        let dirs = carried::take(dir.path(), &files).expect("the carried flows");
        assert_eq!(dirs.len(), 2);
        let settings = dir.path().join("install.toml");
        std::fs::write(&settings, format!("start_check_typo = true\n{SAMPLE}")).unwrap();
        let waits = dir.path().join(carried::TAKEN_INTO).join("agents/waits.toml");
        let text = std::fs::read_to_string(&waits).unwrap();
        let key = "not_paused";
        let typo = "not_pausedd";
        assert!(text.contains(key));
        std::fs::write(&waits, text.replacen(key, typo, 1)).unwrap();

        let check_waits = |bad_file, act_has_unknown_key| {
            let reading = read(&dirs, &With::Settings(settings.clone()), dir.path());
            let said = reading.faults.join("\n");
            for file in ["agents/installation.toml", "agents/session.toml"] {
                assert_eq!(
                    said.matches(file).count(),
                    usize::from(bad_file == Some(file)),
                    "{said}"
                );
            }
            assert_eq!(
                said.matches("unknown field `act_typo`").count(),
                usize::from(act_has_unknown_key),
                "{said}"
            );
            assert_eq!(said.matches(&format!("unknown field `{typo}`")).count(), 1, "{said}");
            assert_eq!(said.matches(&format!("missing field `{key}`")).count(), 1, "{said}");
            assert_eq!(said.matches("unknown field `start_check_typo`").count(), 1, "{said}");
            assert!(reading.ready().is_none());
        };
        check_waits(None, false);
        let installation = waits.with_file_name("installation.toml");
        let original_installation = std::fs::read_to_string(&installation).unwrap();
        std::fs::write(&installation, "[not_closed\n").unwrap();
        check_waits(Some("agents/installation.toml"), false);

        let act = waits.parent().unwrap().join("tools/act.toml");
        let original_act = std::fs::read_to_string(&act).unwrap();
        std::fs::write(&act, format!("act_typo = true\n{original_act}")).unwrap();
        check_waits(Some("agents/installation.toml"), true);
        std::fs::write(installation, original_installation).unwrap();
        std::fs::write(waits.with_file_name("session.toml"), "[not_closed\n").unwrap();
        check_waits(Some("agents/session.toml"), true);
    }

    // Every unknown key of a settings file is said at once, with its place in the file, beside every fault that follows from
    // the file read without them: a project held, and what the outside cannot be read for. A file that does not fit its
    // shape is not read, so that nothing of the outside is read for it. Fails where only the first unknown key is said,
    // where a key is said twice, or where the outside is read for settings that are not.
    #[test]
    fn every_unknown_key_of_a_settings_file_is_said_at_once_and_the_outside_is_read_only_of_settings_that_are_read() {
        let dir = tempfile::tempdir().expect("a directory");
        let flows = Flows::Directories(vec![flows().join("engineer")]);
        let (file, data) = installation(dir.path(), |text| {
            format!("first_unknown = 1\nsecond_unknown = 2\n{text}")
        });
        let checked = checking(&data, &flows, &file, None);
        let said = checked.wrong.join("\n");
        for key in ["first_unknown", "second_unknown"] {
            let at = format!("{}: {key}: unknown field `{key}`", file.display());
            assert_eq!(said.matches(&at).count(), 1, "{said}");
        }
        assert!(said.contains("projects.lacking: held"), "{said}");
        assert!(said.contains("agents: under no account: "), "{said}");
        // Settings of a value of another kind than its shape's are not read at all.
        let other = tempfile::tempdir().expect("a directory");
        let (file, data) = installation(other.path(), |text| text.replace("slots = 2", "slots = \"two\""));
        let checked = checking(&data, &flows, &file, None);
        let said = checked.wrong.join("\n");
        assert!(said.contains("slots"), "{said}");
        assert!(!said.contains("agents: under no account"), "{said}");
        assert!(!said.contains("projects.lacking"), "{said}");
        assert!(checked.found.is_empty());
    }

    // The App's private key that cannot be read keeps the engine from starting, and is said once, in the words of the one
    // function that says it, by the read the start goes by and by the check, whose project on GitHub is one that is not
    // held, so that the read of its host would meet the key as well. Fails where either does not say it, says it twice,
    // or says it in other words.
    #[test]
    fn a_private_key_that_cannot_be_read_is_said_once_by_the_read_of_the_start_and_by_the_check() {
        let dir = tempfile::tempdir().expect("a directory");
        let key = dir.path().join("none.pem");
        let (file, data) = installation(dir.path(), |text| {
            format!(
                "{text}\n[projects.example.github]\nrepository = \"owner/example\"\n\n[github_app]\napp_id = 1\n\
                 installation_id = 2\nprivate_key = \"{}\"\n",
                key.display()
            )
        });
        // A project on GitHub branches from the main its host last gave, a reference of the remote's.
        git(
            &dir.path().join("example"),
            &["update-ref", "refs/remotes/origin/main", "refs/heads/main"],
        );
        let said = carry::settings::GitHubApp {
            app_id: 1,
            installation_id: 2,
            private_key: key.clone(),
        }
        .key_fault()
        .expect("a key that is not there is a fault");
        let dirs = vec![flows().join("engineer")];
        let read = read(&dirs, &With::Settings(file.clone()), &data);
        assert_eq!(
            read.faults.iter().filter(|fault| **fault == said).count(),
            1,
            "{:?}",
            read.faults
        );
        let checked = checking(&data, &Flows::Directories(dirs), &file, None);
        assert!(
            !checked
                .wrong
                .iter()
                .any(|line| line.starts_with("projects.example: held")),
            "the project is held, so its host is not read: {:?}",
            checked.wrong
        );
        assert_eq!(
            checked.wrong.iter().filter(|fault| fault.contains(&said)).count(),
            1,
            "{:?}",
            checked.wrong
        );
    }

    // Accounts that cannot be read are said once, in the store's words, and the agents' program is not also said to be
    // asked under no account, which would say that none is in use, as is not known. Fails where the accounts are said
    // twice or not at all, where no account is said as well, or where naming one is offered for a store it would not help.
    #[test]
    fn accounts_that_cannot_be_read_are_said_once_and_no_account_is_said_besides() {
        let dir = tempfile::tempdir().expect("a directory");
        let (file, data) = installation(dir.path(), |text| text);
        std::fs::write(
            data.join(carry::session::INSTALLATION),
            "6a1f3c2e-8d4b-4e7a-9c5f-2b8e1d0a7f43\n",
        )
        .unwrap();
        std::fs::write(data.join(store::FILE), "this is no database").unwrap();
        let flows = Flows::Directories(vec![flows().join("engineer")]);
        for account in [Some("work"), None] {
            let checked = checking(&data, &flows, &file, account);
            let said = checked.wrong.join("\n");
            let unread: Vec<&String> = (checked.wrong.iter())
                .filter(|line| line.contains("the accounts cannot be read"))
                .collect();
            assert_eq!(unread.len(), 1, "{account:?}: {said}");
            assert!(!unread[0].contains("--account"), "{account:?}: {said}");
            assert!(!said.contains("under no account"), "{account:?}: {said}");
            assert!(!checked.found.join("\n").contains("taken to be a token"), "{account:?}");
        }
    }

    // A store that lacks migrations the program has gives its accounts as the program's opening would leave them: the
    // account named and the account in use are read, with no word of a credential taken to be a token or of naming the
    // account, the store and the data directory are as they were, and the check's own directory holds no copy of the
    // store afterwards. A store that holds a migration this program does not have, or has no record of them, is a fault
    // said with the migrations, with no account taken and none offered. Fails where a store a migration behind is a fault,
    // where either read changes the data directory, or where a refusal is read as an account.
    #[test]
    fn a_store_that_lacks_a_migration_gives_its_accounts_and_any_other_refusal_is_a_fault() {
        let dir = tempfile::tempdir().expect("a directory");
        let temp = tempfile::tempdir().expect("a directory for the check");
        let record = |what: store::AccountAct, kind: Option<store::AccountKind>, at: u64| store::AccountRecord {
            name: "work".to_string(),
            what,
            kind,
            program: (what == store::AccountAct::Added).then(|| "codex".to_string()),
            at: work::Time(1_795_000_000_000 + at),
            taker: store::AccountTaker::Owner,
            left_resets: None,
            left_ceiling: None,
        };
        let mut kept = Store::open(dir.path().join(store::FILE)).unwrap();
        kept.keep_account(&record(store::AccountAct::Added, Some(store::AccountKind::Login), 0))
            .unwrap();
        kept.keep_account(&record(store::AccountAct::Taken, None, 1000))
            .unwrap();
        drop(kept);
        // The store as it was before the migration that made the table `began_on`, the program's newest when this test
        // was written; a migration, once merged, is not changed.
        const BEHIND: &str = "202612040137-keep-the-head-each-round-of-a-line-of-tests-began-on.sql";
        let file = rusqlite::Connection::open(dir.path().join(store::FILE)).unwrap();
        file.execute_batch("DROP TABLE began_on").unwrap();
        file.execute("DELETE FROM migrations WHERE name = ?1", [BEHIND])
            .unwrap();
        drop(file);
        let before = held_by(dir.path());
        let login = service::Account {
            addition: None,
            name: "work".to_string(),
            kind: store::AccountKind::Login,
            program: "codex".to_string(),
        };
        let codex = ["codex".to_string()];
        let claude = ["claude".to_string()];
        assert_eq!(
            account_named(dir.path(), "work", temp.path(), &codex),
            Named::Added(login.clone())
        );
        assert_eq!(account_in_use(dir.path(), temp.path(), &codex), Ok(Some(login.clone())));
        assert_eq!(
            account_in_use(dir.path(), temp.path(), &claude),
            Ok(Some(login.clone())),
            "the account in use is one, whichever program it was added for and whichever the settings give a table of"
        );
        assert_eq!(
            account_named(dir.path(), "work", temp.path(), &claude),
            Named::Added(login.clone()),
            "an account added for another program than a table the settings give is an account added, with its program"
        );
        assert_eq!(held_by(dir.path()), before, "the read changed the data directory");
        assert_eq!(
            held_by(temp.path()),
            Vec::new(),
            "the copy was left in the directory of the check"
        );
        for fault in [
            store::Fault::UnknownMigrations(vec!["209912312359-from-a-later-program.sql".to_string()]),
            store::Fault::NoMigrationRecord,
        ] {
            let Named::Wrong(said) = named(dir.path(), "work", None, Err(fault.clone())) else {
                panic!("{fault:?} is a fault");
            };
            assert!(
                said.contains(&format!("the accounts cannot be read: {fault}")),
                "{said}"
            );
            let said = in_use(dir.path(), Err(fault)).unwrap_err();
            assert!(!said.contains("--account"), "{said}");
        }
    }

    // The directory the check makes is gone when its lines are read, so that none names a place in it: the program's own
    // flows are said as what they are, and any other place as the directory of the check, whether the directory is named
    // as it was made or as the system names it behind a link. Fails where a path of the directory is left in a line.
    #[test]
    fn no_line_of_the_check_names_a_place_in_the_directory_it_made() {
        let dir = tempfile::tempdir().expect("a directory");
        let made = dir.path().join("check");
        std::fs::create_dir(&made).unwrap();
        let real = std::fs::canonicalize(&made).unwrap();
        let lines = vec![
            format!(
                "projects.a: held, has no file x, which {}/flows/agents/session.toml names",
                made.display()
            ),
            format!("agents: {}/profile/settings.json cannot be read", real.display()),
            format!("{}/flows/engineer: {}/gh", real.display(), real.display()),
            "an unrelated line".to_string(),
        ];
        let said = without_temp(lines, &made);
        assert_eq!(
            said,
            [
                "projects.a: held, has no file x, which the flows built into the program/agents/session.toml names",
                "agents: the temporary directory of the check/profile/settings.json cannot be read",
                "the flows built into the program/engineer: the temporary directory of the check/gh",
                "an unrelated line",
            ]
        );
    }

    // A directory that is none is said and stops the check before anything is made. Fails where it is passed, or where
    // something is made for it.
    #[test]
    fn a_data_directory_that_is_none_stops_the_check() {
        let dir = tempfile::tempdir().expect("a directory");
        // The settings file is not there: the check stops before it is read, and one that went on would say a fault more.
        let file = dir.path().join("install.toml");
        let none = dir.path().join("none");
        let checked = checking(&none, &Flows::Carried, &file, None);
        assert_eq!(checked.wrong.len(), 1, "{:?}", checked.wrong);
        assert!(checked.wrong[0].contains("no such directory"), "{:?}", checked.wrong);
        assert!(!none.exists());
    }

    // The works of the store are read as the engine's start reads them: a flow of a work, ended or not, that the engine
    // would not run is said, once for the flow with how many works are on it and the first; a flow it runs is not, and
    // the store is left as it was. Fails where a work of a flow not run is passed, where a flow run is said, where the
    // flows run are not those the check was given, or where the read changes the data directory.
    #[test]
    fn a_work_in_the_store_of_a_flow_the_engine_would_not_run_is_said_once_for_its_flow() {
        let dir = tempfile::tempdir().expect("a directory");
        let (file, data) = installation(dir.path(), |text| text);
        drop(Store::open(data.join(store::FILE)).unwrap());
        let db = rusqlite::Connection::open(data.join(store::FILE)).unwrap();
        for (item, flow) in [(1, "engineer"), (2, "gone"), (3, "gone"), (4, "deliver")] {
            db.execute("INSERT INTO items (title, added) VALUES ('an item', 1)", [])
                .unwrap();
            db.execute(
                "INSERT INTO works (item, flow, added) VALUES (?1, ?2, 1)",
                rusqlite::params![item, flow],
            )
            .unwrap();
        }
        drop(db);
        let before = held_by(&data);
        let said = |flows: &Flows| -> Vec<String> {
            let checked = checking(&data, flows, &file, None);
            (checked.wrong.into_iter())
                .filter(|line| line.contains("none of the flows the engine would run"))
                .collect()
        };
        let carried = said(&Flows::Carried);
        assert_eq!(carried.len(), 1, "{carried:?}");
        assert!(
            carried[0].contains("the flow gone is none") && carried[0].contains("2 works on it, the first W2"),
            "{carried:?}"
        );
        // Only the engineer's flow is run: the work of the deliver flow is of a flow not run.
        let only = said(&Flows::Directories(vec![flows().join("engineer")]));
        assert_eq!(only.len(), 2, "{only:?}");
        assert!(only[0].contains("the flow deliver is none") && only[0].contains("1 work on it, the first W4"));
        assert!(
            only[1].contains("the flow gone is none") && only[1].contains("(engineer)"),
            "{only:?}"
        );
        assert_eq!(held_by(&data), before, "the read changed the data directory");
    }

    // The account in use is the one the store's records say, read without the store being opened to write, and none
    // where the directory holds no store. Fails where the store is made or changed by the read.
    #[test]
    fn the_account_in_use_is_read_from_the_store_and_a_directory_with_no_store_has_none() {
        let dir = tempfile::tempdir().expect("a directory");
        let temp = tempfile::tempdir().expect("a directory for the check");
        let codex = ["codex".to_string()];
        assert_eq!(account_in_use(dir.path(), temp.path(), &codex), Ok(None));
        assert!(!dir.path().join(store::FILE).exists(), "the read made a store");
        let mut kept = Store::open(dir.path().join(store::FILE)).unwrap();
        let record = |name: &str, what: store::AccountAct, at: u64| store::AccountRecord {
            name: name.to_string(),
            what,
            kind: (what == store::AccountAct::Added).then_some(store::AccountKind::Login),
            program: (what == store::AccountAct::Added).then(|| "codex".to_string()),
            at: work::Time(1_795_000_000_000 + at),
            taker: store::AccountTaker::Owner,
            left_resets: None,
            left_ceiling: None,
        };
        kept.keep_account(&record("work", store::AccountAct::Added, 0)).unwrap();
        kept.keep_account(&record("work", store::AccountAct::Taken, 1000))
            .unwrap();
        drop(kept);
        let before = held_by(dir.path());
        assert_eq!(
            account_in_use(dir.path(), temp.path(), &codex),
            Ok(Some(service::Account {
                addition: None,
                name: "work".to_string(),
                kind: store::AccountKind::Login,
                program: "codex".to_string(),
            })),
            "the account in use is known by what its credential was as it was added"
        );
        assert_eq!(held_by(dir.path()), before, "the read changed the data directory");
    }

    // The account the check is asked under by its name is the store's record of it: an account added is known by what its
    // credential was as it was added, one removed or never added is not one, where the directory holds no store it is
    // taken to be a token, and a file that is no store is a fault. Fails where a login is taken for a token, a removed
    // account is run under, a file that is no store is taken for an empty one, or the store is made or changed by the
    // read.
    #[test]
    fn an_account_is_named_as_the_store_says_it_was_added_and_a_directory_with_no_store_has_a_token() {
        let dir = tempfile::tempdir().expect("a directory");
        let temp = tempfile::tempdir().expect("a directory for the check");
        let codex = ["codex".to_string()];
        let account = |name: &str, kind| service::Account {
            addition: None,
            name: name.to_string(),
            kind,
            program: "codex".to_string(),
        };
        let token = |name: &str| account(name, store::AccountKind::Token);
        let Named::Assumed(assumed, why) = account_named(dir.path(), "work", temp.path(), &codex) else {
            panic!("a directory with no store says nothing of the account");
        };
        assert_eq!(assumed, token("work"));
        assert!(why.contains("holds no store"), "{why}");
        assert!(!dir.path().join(store::FILE).exists(), "the read made a store");
        let mut kept = Store::open(dir.path().join(store::FILE)).unwrap();
        let record =
            |name: &str, what: store::AccountAct, kind: Option<store::AccountKind>, at: u64| store::AccountRecord {
                name: name.to_string(),
                what,
                kind,
                program: (what == store::AccountAct::Added).then(|| "codex".to_string()),
                at: work::Time(1_795_000_000_000 + at),
                taker: store::AccountTaker::Owner,
                left_resets: None,
                left_ceiling: None,
            };
        for kept_record in [
            record("plan", store::AccountAct::Added, Some(store::AccountKind::Login), 0),
            record("key", store::AccountAct::Added, Some(store::AccountKind::Token), 1000),
            record("key", store::AccountAct::Removed, None, 2000),
        ] {
            kept.keep_account(&kept_record).unwrap();
        }
        drop(kept);
        let before = held_by(dir.path());
        assert_eq!(
            account_named(dir.path(), "plan", temp.path(), &codex),
            Named::Added(account("plan", store::AccountKind::Login))
        );
        for gone in ["key", "never"] {
            let Named::Wrong(why) = account_named(dir.path(), gone, temp.path(), &codex) else {
                panic!("{gone} is no account added");
            };
            assert!(why.contains(&format!("no account named {gone} is added")), "{why}");
        }
        assert_eq!(held_by(dir.path()), before, "the read changed the data directory");
        // A file that is no store is a fault, not an account of no kind.
        std::fs::write(dir.path().join(store::FILE), "not a database").unwrap();
        let Named::Wrong(why) = account_named(dir.path(), "plan", temp.path(), &codex) else {
            panic!("a file that is no store says no account");
        };
        assert!(why.contains("the accounts cannot be read"), "{why}");
    }

    // A variable the flows give every agent's program that the installation's settings also keep of the engine's
    // environment (`agents.env`) is a fault of the engine's, said as it starts, with the key that names it; without it
    // the engine starts with no fault. Well under a millisecond: the one test that `start` asks for these faults, which
    // the test of the function alone does not show.
    #[test]
    fn a_setting_that_keeps_a_variable_the_flows_give_every_agents_program_keeps_the_engine_from_starting() {
        let dir = tempfile::tempdir().expect("a directory");
        let mut settings = settings(dir.path());
        let beside =
            beside(&[flows().join("engineer")], &[], &mut Parsed::default()).expect("the files beside the flows");
        assert_eq!(start(&settings, &beside, &[engineer()]).faults, Vec::<String>::new());
        settings.agents.env = vec!["GIT_ALLOW_PROTOCOL".to_string()];
        let started = start(&settings, &beside, &[engineer()]);
        assert_eq!(started.faults.len(), 1, "{:?}", started.faults);
        assert!(
            started.faults[0].starts_with("agents.env: GIT_ALLOW_PROTOCOL"),
            "{:?}",
            started.faults
        );
    }

    // What the page checks of a file before it writes it or stops the engine for it is what the engine finds as it starts,
    // by the same functions: the sample, whose project's repository holds a declaration, is right and holds no project;
    // a GitHub App whose private key cannot be read, which the reader of the settings alone takes, is a fault, said with
    // its key; and a text that is not the settings is faults and holds nothing. Fails where the page's check is
    // looser than the engine's start, as the page's reader of the settings alone is.
    #[test]
    fn what_the_page_checks_of_a_file_is_what_the_engine_finds_as_it_starts() {
        let dir = tempfile::tempdir().expect("a directory");
        let repo = dir.path().join("repo");
        repository(&repo, Some(&declaration()));
        let text = SAMPLE.replace("/path/to/the/repository", &repo.display().to_string());
        let beside =
            beside(&[flows().join("engineer")], &[], &mut Parsed::default()).expect("the files beside the flows");
        let flows = [engineer()];
        let running = carry::Settings::read(&text, &crate::programs()).expect("the sample reads");
        let nothing = |_: &carry::Settings| Vec::new();
        let judged = |text: &str| {
            started_on(
                text,
                (&flows, &beside, dir.path()),
                (&running, &nothing),
                &web::settings::Judging::default(),
            )
        };
        let found = judged(&text);
        assert_eq!((found.faults, found.held), (Vec::<String>::new(), Vec::<String>::new()));
        let on_github = format!(
            "{text}\n[projects.example.github]\nrepository = \"owner/name\"\n\n[github_app]\napp_id = 1\n\
             installation_id = 2\nprivate_key = \"{}\"\n",
            dir.path().join("missing.pem").display()
        );
        assert!(
            carry::Settings::read(&on_github, &crate::programs()).is_ok(),
            "the reader of the settings alone takes a key that cannot be read"
        );
        let found = judged(&on_github);
        assert!(
            found
                .faults
                .iter()
                .any(|fault| fault.starts_with("github_app.private_key:")),
            "{:?}",
            found.faults
        );
        let found = judged("[owner]\n");
        assert!(!found.faults.is_empty() && found.held.is_empty(), "{found:?}");
    }

    /// What the page's judgment of a text needs, made once for a test that judges several: a repository whose main holds the
    /// files the sample's declaration names, the files beside the engineer's flow and that flow.
    struct Rig {
        dir: tempfile::TempDir,
        repo: PathBuf,
        beside: flow::agents::Agents,
        flows: [Compiled; 1],
    }

    impl Rig {
        fn new() -> Rig {
            let dir = tempfile::tempdir().expect("a directory");
            let repo = dir.path().join("repo");
            repository(&repo, Some(&declaration()));
            let beside =
                beside(&[flows().join("engineer")], &[], &mut Parsed::default()).expect("the files beside the flows");
            Rig {
                dir,
                repo,
                beside,
                flows: [engineer()],
            }
        }

        /// The page's judgment of `text` as the settings of an engine that runs on the sample, with these works not ended
        /// and this account in use.
        fn judged_with(
            &self,
            text: &str,
            unfinished: Vec<service::WorkUse>,
            in_use: Option<(&str, &str)>,
        ) -> web::settings::StartReading {
            self.judged_against(SAMPLE, text, unfinished, in_use)
        }

        /// The page's judgment of `text` as the settings of an engine that runs on the settings `running` gives.
        fn judged_against(
            &self,
            running: &str,
            text: &str,
            unfinished: Vec<service::WorkUse>,
            in_use: Option<(&str, &str)>,
        ) -> web::settings::StartReading {
            let at_repo = |text: &str| text.replace("/path/to/the/repository", &self.repo.display().to_string());
            let running = carry::Settings::read(&at_repo(running), &crate::programs()).expect("the sample reads");
            let nothing = |_: &carry::Settings| Vec::new();
            started_on(
                &at_repo(text),
                (&self.flows, &self.beside, self.dir.path()),
                (&running, &nothing),
                &web::settings::Judging {
                    in_use: in_use.map(|(account, program)| web::settings::InUse {
                        account: account.to_string(),
                        program: program.to_string(),
                    }),
                    unfinished,
                },
            )
        }
    }

    /// A work that has not ended, of an item of the sample's project at this level, pinned to an account where one is given.
    fn work_of(number: u64, level: &str, pin: Option<(&str, &str)>) -> service::WorkUse {
        service::WorkUse {
            work: store::WorkNumber(number),
            item: store::ItemNumber(number),
            project: Some("example".to_string()),
            level: Some(level.to_string()),
            pin: pin.map(|(account, program)| store::Pin {
                account: account.to_string(),
                program: program.to_string(),
            }),
        }
    }

    // Settings that give the program of the account in use no table are refused, whether or not any work has not ended:
    // the page refuses the save before it writes, the restart and the engine's step the same. Here the account in use was
    // added for `codex`, and the sample gives `claude` alone a table. Fails where the judgment looks at the works first,
    // or leaves this to the command `settings check`, so that a save may take the table away.
    #[test]
    fn settings_that_give_no_table_to_the_program_of_the_account_in_use_are_refused_whatever_works_there_are() {
        let rig = Rig::new();
        for unfinished in [Vec::new(), vec![work_of(1, "1", None)]] {
            let found = rig.judged_with(SAMPLE, unfinished.clone(), Some(("main", "codex")));
            assert!(
                found
                    .faults
                    .iter()
                    .any(|fault| fault.contains("the account in use, main, was added for codex")),
                "{unfinished:?}: {:?}",
                found.faults
            );
        }
        let found = rig.judged_with(SAMPLE, Vec::new(), Some(("main", "claude")));
        assert_eq!(
            found.faults,
            Vec::<String>::new(),
            "settings that keep the table are not refused"
        );
        let found = rig.judged_with(SAMPLE, Vec::new(), None);
        assert_eq!(
            found.faults,
            Vec::<String>::new(),
            "with no account in use there is none to refuse for"
        );
    }

    /// The sample's settings with a table of the program `codex` beside `claude`'s.
    fn sample_with_codex() -> String {
        format!(
            "{SAMPLE}\n[agents.programs.codex]\ncommand = \"codex\"\n\n[agents.programs.codex.models]\n\
             1 = \"gpt-6-luna\"\n2 = \"gpt-6.1-terra\"\n3 = \"gpt-6.2-sol\"\n4 = \"gpt-6.2-astra\"\n\n[agents.programs.codex.efforts]\n\
             1 = \"low\"\n2 = \"medium\"\n3 = \"high\"\n4 = \"xhigh\"\n{}",
            ["gpt-6-luna", "gpt-6.1-terra", "gpt-6.2-sol", "gpt-6.2-astra"]
                .map(|model| format!(
                    "\n[agents.programs.codex.prices.\"{model}\"]\ninput = 0.25\ncached = 0.025\noutput = 2.0\n"
                ))
                .concat()
        )
    }

    // Settings that take away a level a work not ended stands at are refused with that work named, by the same judgment
    // the save and the restart use; with no such work they are not. Fails where a level is taken away from a work that
    // stands at it, or where the refusal is made with none.
    #[test]
    fn settings_that_take_away_a_level_a_work_not_ended_stands_at_are_refused_with_the_work() {
        let without_level = SAMPLE
            .replace(
                "[agents.levels.1]\n# new_session_at = 200000\ndesc = \"Easy work: small and clear, with little to work out\"\n\n",
                "",
            )
            .replace("1 = \"claude-haiku-5-5\"\n", "")
            .replace("1 = \"xhigh\"\n", "")
            .replace("1 = 500000\n", "");
        assert!(
            carry::Settings::read(&without_level, &crate::programs()).is_ok(),
            "the reader of the settings alone takes a file without level 1"
        );
        let rig = Rig::new();
        let found = rig.judged_with(&without_level, vec![work_of(7, "1", None)], None);
        let taken = found.taken.expect("a work stands at the level taken away");
        assert!(taken.contains("the level 1") && taken.contains("(W7)"), "{taken}");
        let found = rig.judged_with(&without_level, vec![work_of(7, "3", None)], None);
        assert_eq!(found.taken, None, "no work stands at level 1");
        let found = rig.judged_with(&without_level, Vec::new(), None);
        assert_eq!(found.taken, None, "no work has not ended");
    }

    // Settings that lower the highest level an item may be at below the level of a work not ended are refused with that
    // work named, and a work at or below it is not named. Fails where only the levels the settings list are looked at.
    #[test]
    fn settings_that_lower_the_highest_level_an_item_may_be_at_below_a_work_not_ended_are_refused_with_the_work() {
        let lowered = SAMPLE
            .replace("highest_level = \"3\"", "highest_level = \"2\"")
            .replace("root_level = \"3\"", "root_level = \"2\"");
        let found = Rig::new().judged_with(&lowered, vec![work_of(7, "3", None), work_of(8, "2", None)], None);
        let taken = found
            .taken
            .expect("a work stands above the highest level an item may be at");
        assert!(
            taken.contains("the level 3")
                && taken.contains("the highest level an item may be at")
                && taken.contains("(W7)"),
            "{taken}"
        );
        assert!(!taken.contains("(W8)"), "{taken}");
    }

    // Settings that take away the table of the program a work not ended's item is pinned to are refused with that work
    // named; with no work pinned to it, or the table kept, they are not. Fails where the table is taken away from a work
    // pinned to its program, or where the refusal is made with none.
    #[test]
    fn settings_that_take_away_the_table_of_the_program_a_work_not_ended_is_pinned_to_are_refused_with_the_work() {
        // An engine that runs with a table of `codex` beside `claude`'s is given settings that leave it out.
        let with_codex = sample_with_codex();
        assert!(
            carry::Settings::read(&with_codex, &crate::programs()).is_ok(),
            "the settings with a table of codex read"
        );
        let rig = Rig::new();
        let pinned = vec![work_of(9, "1", Some(("home", "codex")))];
        let found = rig.judged_against(&with_codex, SAMPLE, pinned, None);
        let taken = found.taken.expect("a work is pinned to an account of the program");
        assert!(
            taken.contains("the table of the program codex") && taken.contains("(W9)"),
            "{taken}"
        );
        let found = rig.judged_against(&with_codex, SAMPLE, vec![work_of(9, "1", None)], None);
        assert_eq!(found.taken, None, "no work is pinned to the program");
        let found = rig.judged_against(
            &with_codex,
            &with_codex,
            vec![work_of(9, "1", Some(("home", "codex")))],
            None,
        );
        assert_eq!(found.taken, None, "the table is still there");
    }

    /// An engine that runs on these settings, with a data directory under `dir`: the loop with the real carriers, the
    /// watch of each project, and what puts settings in force in it. An account for this program is added and taken as
    /// the one in use where a program is given.
    struct Engine {
        handle: service::Handle,
        watching: Arc<applying::Watching>,
        applying: Applying,
        /// The settings as the page shows the engine running with them.
        running: Arc<Swap<serde_json::Value>>,
        /// What the route of the copies is told.
        copies: Arc<Swap<web::Copies>>,
        /// The levels, the projects and the times the pages read.
        standing: Arc<Swap<service::Standing>>,
    }

    async fn engine_on(dir: &Path, base: &str, in_use: Option<&str>) -> Engine {
        let programs = crate::programs();
        let settings = carry::Settings::read(base, &programs).expect("the settings read");
        let (dirs, compiled) = every_flow();
        let beside = beside(&dirs, &compiled, &mut Parsed::default()).expect("the files beside the flows");
        let data = dir.join("data");
        std::fs::create_dir(&data).expect("a data directory");
        let carried = carry::carry(settings.clone(), programs, &data, beside, &compiled).expect("carried");
        let mut store = Store::open(data.join(store::FILE)).expect("the store opens");
        if let Some(program) = in_use {
            let record = |what, kind, program: Option<&str>| store::AccountRecord {
                name: "home".to_string(),
                what,
                kind,
                program: program.map(str::to_string),
                at: work::Time(0),
                taker: store::AccountTaker::Owner,
                left_resets: None,
                left_ceiling: None,
            };
            for kept in [
                record(store::AccountAct::Added, Some(store::AccountKind::Token), Some(program)),
                record(store::AccountAct::Taken, None, None),
            ] {
                store::Storage::keep_account(&mut store, &kept).expect("the account is kept");
            }
        }
        let starts: Arc<dyn carry::Starts> =
            Arc::new(store::NightlyStarts::open(data.join(store::FILE)).expect("starts"));
        let (service, inbox) = Service::open(
            Box::new(store),
            compiled.clone(),
            carried.carriers,
            Arc::new(SystemClock),
            driver::Launch::new("test", &["claude", "codex"]),
        )
        .expect("the loop opens");
        let handle = service.handle();
        tokio::spawn(service.run(inbox));
        let watching = Arc::new(applying::Watching::new(
            handle.clone(),
            None,
            (BTreeMap::new(), BTreeMap::new()),
            starts,
        ));
        for watched in carried.watches {
            watching.watch(watched);
        }
        let (shown, standing) = applying::Cells::of(&settings, settings.levels().expect("the levels")).expect("shown");
        let copies = Swap::new(
            keeping(&data, None, None, Vec::new())
                .expect("the copies are kept on the machine")
                .about(),
        );
        let cells = applying::Cells {
            running: Swap::new(shown),
            standing: Swap::new(standing),
            copies: Some(copies.clone()),
        };
        let (running, standing) = (cells.running.clone(), cells.standing.clone());
        let applying = Applying::new(
            carried.carrying.clone(),
            handle.clone(),
            watching.clone(),
            cells,
            data.clone(),
        );
        Engine {
            handle,
            watching,
            applying,
            running,
            copies,
            standing,
        }
    }

    // The loop judges settings again, with the account in use as the loop holds it, so that an account taken between the
    // page's check and the step cannot be left with a program the settings give no table. Settings that give no table of
    // the program of the account in use are refused through `Applying::apply` with the account said, nothing is put in
    // force, and the same text with the table is put in force. Fails where the loop's step judges only the works.
    #[tokio::test]
    async fn the_loops_step_refuses_settings_that_give_no_table_to_the_program_of_the_account_in_use() {
        let dir = tempfile::tempdir().expect("a directory");
        let repo = dir.path().join("repo");
        repository(&repo, Some(&declaration()));
        let at_repo = |text: &str| text.replace("/path/to/the/repository", &repo.display().to_string());
        let (base, without) = (at_repo(&sample_with_codex()), at_repo(SAMPLE));
        let engine = engine_on(dir.path(), &base, Some("codex")).await;
        let before = engine.running.get();
        let why = (engine.applying.apply(without).await).expect_err("no table of the program of the account in use");
        assert!(why.contains("the account in use, home, was added for codex"), "{why}");
        assert_eq!(
            *engine.running.get(),
            *before,
            "the page still shows the settings that run"
        );
        assert!(
            engine
                .applying
                .carrying()
                .settings()
                .agents
                .programs
                .contains_key("codex"),
            "the carriers hold the settings that run"
        );
        let changed = base.replace("title_max = 20", "title_max = 21");
        (engine.applying.apply(changed).await).expect("the settings that keep the table are put in force");
        assert_eq!(engine.applying.carrying().settings().items.title_max, 21);
    }

    // The copies of the database are kept as the settings last say: putting in force settings that give another plan
    // ends the task that kept them and starts one that keeps them as the new plan says, and the route of the copies is
    // told. Fails where the old task goes on, where none is started, or where the route is told the old plan.
    #[tokio::test]
    async fn settings_that_change_where_the_copies_go_end_the_task_that_kept_them_and_start_another() {
        let dir = tempfile::tempdir().expect("a directory");
        let repo = dir.path().join("repo");
        repository(&repo, Some(&declaration()));
        let key = dir.path().join("app.pem");
        std::fs::write(&key, "a key").expect("a key file");
        let base = SAMPLE.replace("/path/to/the/repository", &repo.display().to_string());
        let backed = |keep: usize| {
            format!(
                "{base}\n[github_app]\napp_id = 1\ninstallation_id = 2\nprivate_key = \"{}\"\n\n[backup]\n\
                 repository = \"owner/copies\"\nkeep = {keep}\n",
                key.display()
            )
        };
        let engine = engine_on(dir.path(), &base, None).await;
        let (told, ended) = (&engine.copies, || async {
            for _ in 0..50 {
                tokio::task::yield_now().await;
            }
        });
        assert!(
            engine.applying.kept().is_none(),
            "none keeps them before settings that name a plan"
        );
        engine
            .applying
            .apply(backed(3))
            .await
            .expect("copies off the machine are named");
        let first = engine.applying.kept().expect("a task keeps the copies");
        assert_eq!((told.get().keep, told.get().off_machine), (3, true));
        engine
            .applying
            .apply(backed(4))
            .await
            .expect("another number of copies is kept");
        ended().await;
        let second = engine.applying.kept().expect("a task keeps the copies");
        assert!(first.is_finished(), "the task of the first plan ended");
        assert!(!second.is_finished(), "the task of the second plan runs");
        assert_eq!((told.get().keep, told.get().off_machine), (4, true));
        engine
            .applying
            .apply(base.clone())
            .await
            .expect("the copies are kept on the machine alone again");
        ended().await;
        assert!(second.is_finished(), "the task of the second plan ended");
        assert_eq!(
            (told.get().keep, told.get().off_machine),
            (carry::settings::KEEP, false)
        );
    }

    // Settings put in force through the loop of an engine that runs, one key of each family together, are the settings
    // the engine goes on with, the page shows the engine running what the file gives (no key of the file is listed as run
    // with another value), and the driver holds the slots. Fails where a key is refused as the engine puts it in force,
    // or the settings the carriers or the page hold are those before it, or the slots are not the file's.
    #[tokio::test]
    async fn each_family_of_keys_is_put_in_force_in_the_running_engine_by_one_application() {
        let dir = tempfile::tempdir().expect("a directory");
        let repo = dir.path().join("repo");
        repository(&repo, Some(&declaration()));
        let base = SAMPLE.replace("/path/to/the/repository", &repo.display().to_string());
        let programs = crate::programs();
        let engine = engine_on(dir.path(), &base, None).await;
        let changes = [
            ("default_level = \"2\"", "default_level = \"1\""),
            ("title_max = 20", "title_max = 21"),
            ("children_warn = 10", "children_warn = 11"),
            ("warm_minutes = 55", "warm_minutes = 30"),
            ("2 = \"claude-sonnet-5-5\"", "2 = \"claude-opus-5-5\""),
            ("turn_minutes = 30", "turn_minutes = 31"),
            ("work_budget_usd = 5.0", "work_budget_usd = 6.0"),
            ("language = \"Chinese\"", "language = \"English\""),
            ("\nslots = 2", "\nslots = 3"),
        ];
        let mut text = base.clone();
        for (from, to) in changes {
            assert_eq!(text.matches(from).count(), 1, "the sample has {from} once");
            text = text.replace(from, to);
        }
        (engine.applying.apply(text.clone()).await).unwrap_or_else(|why| panic!("{why}"));
        let new = carry::Settings::read(&text, &programs).expect("the text reads");
        let held = serde_json::to_value(&new).expect("shown");
        assert_eq!(*engine.running.get(), held, "the page shows what the file gives as run");
        assert_eq!(
            serde_json::to_value(engine.applying.carrying().settings()).expect("shown"),
            held,
            "the carriers go on with the file's settings"
        );
        let standing = engine.standing.get();
        let times = standing.times;
        assert_eq!(
            (times.turn, times.queued, times.machine),
            new.wait.ms(),
            "the times the pages read"
        );
        assert_eq!(standing.levels.default(), "1", "the level an item is added at");
        let slots = engine
            .handle
            .read(|driver| driver.slots())
            .await
            .expect("the loop reads");
        assert_eq!(slots["example"].slots, 3);
        // A project added is watched from then on, and one taken out is watched no more: its tasks end.
        let names = |watching: &applying::Watching| watching.watched().into_keys().collect::<Vec<_>>();
        assert_eq!(names(&engine.watching), ["example"]);
        let second = dir.path().join("second");
        repository(&second, Some(&declaration()));
        let with_second = format!(
            "{text}\n[projects.second]\nrepo = \"{}\"\nmain = \"main\"\nslots = 1\n",
            second.display()
        );
        engine.applying.apply(with_second).await.expect("a project is added");
        assert_eq!(names(&engine.watching), ["example", "second"]);
        assert_eq!(
            engine
                .handle
                .read(|driver| driver.slots()["second"].slots)
                .await
                .expect("read"),
            1
        );
        let tasks = engine.watching.watched()["second"].clone();
        assert!(tasks.iter().any(|task| !task.is_finished()), "a task of it runs");
        engine
            .applying
            .apply(text.clone())
            .await
            .expect("a project is taken out");
        assert_eq!(names(&engine.watching), ["example"]);
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        assert!(tasks.iter().all(|task| task.is_finished()), "its tasks ended");
    }

    // Settings put in force while the engine runs make only what a project new to them or moved by them needs: a change
    // of a project's slots, of the commits' identity or of the agents' environment reads no declaration and makes no
    // project; a project the settings add is made with its declaration read once, and is given its watch; one whose
    // repository is another is made again; one they take out is said removed, for its watch to end, and its slots go.
    // Fails where a change that touches no repository makes a project (a start of git for each), where an added project
    // is not carried or is read twice, or where a project taken out is not said.
    #[tokio::test]
    async fn settings_put_in_force_make_only_the_projects_that_are_new_or_moved() {
        let dir = tempfile::tempdir().expect("a directory");
        let settings = settings(dir.path());
        let (dirs, compiled) = every_flow();
        let beside = beside(&dirs, &compiled, &mut Parsed::default()).expect("the files beside the flows");
        let data = dir.path().join("data");
        std::fs::create_dir(&data).expect("a data directory");
        let carried =
            carry::carry(settings.clone(), crate::programs(), &data, beside, &compiled).expect("the carriers are made");
        let carrying = carried.carrying.clone();
        let nothing = (Vec::<String>::new(), Vec::<String>::new());
        let none = Vec::<String>::new();
        let warm_after = |policy: Option<driver::Policy>| policy.expect("a policy").warm["claude"].after_ms;
        let warm_before = warm_after(service::Rounds::policy(&*carried.carriers.agents));

        let mut tuned = settings.clone();
        let example = tuned.projects.get_mut("example").expect("the sample's project");
        example.slots = example.slots.map(|slots| slots + 1);
        tuned.commits.name = "Another".to_string();
        tuned.agents.env.push("ANOTHER_VARIABLE".to_string());
        tuned.items.children_warn -= 1;
        tuned
            .projects
            .get_mut("example")
            .expect("the sample's project")
            .allowed_config = vec!["core.editor".to_string()];
        tuned
            .agents
            .programs
            .get_mut("claude")
            .expect("a table of claude")
            .warm_minutes = 30;
        let prepared = carrying.prepare(tuned.clone()).expect("they can be put in force");
        assert_eq!(prepared.projects(), nothing);
        let (settled, changed) = carrying.commit(prepared);
        assert_eq!(Some(settled.slots["example"]), tuned.projects["example"].slots);
        assert_eq!(
            settled.children,
            Some(tuned.items.children()),
            "what the loop holds of the open children"
        );
        assert!(
            warm_after(settled.policy) < warm_before,
            "what the driver holds of the keep-warm time"
        );
        assert!(
            changed.added.is_empty() && changed.readings.is_empty(),
            "no project was made"
        );
        assert_eq!(changed.removed, none);
        assert_eq!(carrying.settings().commits.name, "Another");
        // What the carriers of the project take of the settings put in force: the rounds take the project as the settings
        // give it, with the identity and the allowed configuration the project's carriers share.
        let rounds = carrying.project_of_rounds("example").expect("the project is carried");
        assert_eq!(rounds.slots, tuned.projects["example"].slots);
        assert_eq!(rounds.identity.get().name, "Another");
        assert_eq!(*rounds.allowed.get(), ["core.editor".to_string()]);
        assert_eq!(
            carrying.local_environment_of("example"),
            Some(vec!["ANOTHER_VARIABLE".to_string()])
        );

        with_project(&mut tuned, dir.path(), "second", Some(&declaration()), false);
        tuned.engine.project = "second".to_string();
        let prepared = carrying.prepare(tuned.clone()).expect("a project may be added");
        assert_eq!(prepared.projects(), (vec!["second".to_string()], none.clone()));
        let (settled, changed) = carrying.commit(prepared);
        assert!(settled.slots.contains_key("second"));
        assert_eq!(
            settled.engine_project, "second",
            "the project the engine's own observations are of"
        );
        assert_eq!(changed.added.len(), 1, "the project is given its watch");
        assert_eq!(changed.readings.len(), 1, "its declaration was read once");
        assert_eq!(changed.removed, none);

        let moved = dir.path().join("moved");
        repository(&moved, Some(&declaration()));
        let mut elsewhere = tuned.clone();
        elsewhere.projects.get_mut("second").expect("the added project").repo = moved;
        let prepared = carrying.prepare(elsewhere.clone()).expect("a project may move");
        assert_eq!(prepared.projects(), (vec!["second".to_string()], none.clone()));
        carrying.commit(prepared);

        let mut without = elsewhere.clone();
        without.projects.remove("second");
        without.engine.project = settings.engine.project.clone();
        let prepared = carrying.prepare(without).expect("a project may be taken out");
        assert_eq!(prepared.projects(), nothing);
        let (settled, changed) = carrying.commit(prepared);
        assert_eq!(changed.removed, ["second".to_string()]);
        assert!(!settled.slots.contains_key("second"));
        assert!(!carrying.settings().projects.contains_key("second"));
    }

    // A project whose declaration cannot be used is held, and every one is said at once with its project's key and why,
    // whatever else is wrong: the declaration main does not hold, one that names no heavy commands, variables it names
    // for the agents' command line that the engine, the settings or the agents' program own, and time limits of its
    // workflows that are no times. None of it keeps the engine from starting, and the project that is fine is not held.
    // Two projects that name one repository are a fault of the engine's, which their declarations do not cause, and
    // keep it from starting.
    #[test]
    fn a_project_whose_declaration_cannot_be_used_is_held_and_each_is_said_with_its_key_and_why() {
        let dir = tempfile::tempdir().expect("a directory");
        let mut settings = settings(dir.path());
        let good = declaration();
        let (unheavy, _) = good
            .split_once("\n[heavy]\n")
            .expect("the declaration names its heavy commands");
        with_project(&mut settings, dir.path(), "other", None, false);
        with_project(&mut settings, dir.path(), "lacking", Some(unheavy), false);
        // The same declaration naming, for the agents' command line, a variable the engine owns, one the agents' program
        // reads itself and one the settings keep of the engine's environment.
        settings.agents.env = vec!["LANGUAGE".to_string()];
        let named = good.replace(
            "RUSTUP_AUTO_INSTALL = \"0\"",
            "PATH = \"/elsewhere\"\nANTHROPIC_BASE_URL = \"https://example.com\"\nLANGUAGE = \"en\"",
        );
        assert_ne!(named, good, "the declaration names the variable that is replaced");
        with_project(&mut settings, dir.path(), "unsafe", Some(&named), false);
        // The same declaration whose full workflow's time limit is no time, and with a measurement whose limit is none.
        let slow = good.replace("too_long = \"2h\"", "too_long = \"two hours\"").replace(
            "\n[pull_request]\n",
            "\n[ci.measure.bench]\nabout = \"the commit\"\nworkflow = \"bench.yml\"\nrunners = [\"14900k\"]\n\
             too_long = \"30\"\nsides = [\"base\", \"twin\", \"head\"]\nreference = \"base\"\ntwin = \"twin\"\n\
             resolution = { seconds = 0.02 }\n\
             inputs = { commit = \"{commit}\", call = \"{call}\", runner = \"{runner}\", slice = \"{first} {rounds} {pieces}\" }\n\
             artifact = \"measurement\"\nfile = \"bench.csv\"\nmetrics = { seconds = \"s\" }\n\n[pull_request]\n",
        );
        assert_ne!(slow, good, "the declaration names the limits that are replaced");
        with_project(&mut settings, dir.path(), "untimed", Some(&slow), false);
        let beside =
            beside(&[flows().join("engineer")], &[], &mut Parsed::default()).expect("the files beside the flows");
        let started = start(&settings, &beside, &[engineer()]);
        assert_eq!(started.faults, Vec::<String>::new(), "no fault of the engine's");
        assert_eq!(started.held.len(), 4, "{:?}", started.held);
        let held = |name: &str| {
            (started.held.iter())
                .find(|line| line.starts_with(&format!("projects.{name}: held")))
                .unwrap_or_else(|| panic!("{name} is held: {:?}", started.held))
        };
        assert!(
            held("other").contains("refs/heads/main:wf-agents.toml, the project's declaration on main where works branch from, cannot be read"),
            "{:?}",
            started.held
        );
        assert!(
            held("lacking").contains("refs/heads/main:wf-agents.toml: ")
                && held("lacking").contains("missing field `heavy`"),
            "{:?}",
            started.held
        );
        let unsafe_line = held("unsafe");
        for fault in [
            "wf-agents.toml [environment]: ANTHROPIC_BASE_URL is read by the agents' program itself, which it would \
             change in a round beside what the records name",
            "wf-agents.toml [environment]: LANGUAGE is one the installation's agents.env keeps of the engine's \
             environment, which a declared value would override",
            "wf-agents.toml [environment]: PATH is the engine's own, which it gives every round itself",
        ] {
            assert!(unsafe_line.contains(fault), "{fault}: {unsafe_line}");
        }
        let untimed = held("untimed");
        assert!(
            untimed.contains("ci.full.too_long: \"two hours\" is no time such as 90m or 2h")
                && untimed.contains("ci.measure.bench.too_long: \"30\" is no time such as 90m or 2h"),
            "{untimed}"
        );
        // Two projects in one repository keep the engine from starting, and neither is held for it.
        let example = settings.projects["example"].clone();
        settings.projects.insert("same".to_string(), example);
        let started = start(&settings, &beside, &[engineer()]);
        assert_eq!(started.faults.len(), 1, "{:?}", started.faults);
        assert!(
            started.faults[0].starts_with("projects.example, projects.same: name one repository, "),
            "{:?}",
            started.faults
        );
        assert_eq!(started.held.len(), 4, "{:?}", started.held);
    }

    // The engine starts with its one project held, as with any: the held project's reason is the only thing said.
    #[test]
    fn the_engine_starts_with_its_only_project_held_and_says_why() {
        let dir = tempfile::tempdir().expect("a directory");
        let mut settings = carry::Settings::read(SAMPLE, &crate::programs()).expect("it reads");
        let repo = dir.path().join("repo");
        repository(&repo, None);
        settings.projects.get_mut("example").expect("the sample's project").repo = repo;
        let beside =
            beside(&[flows().join("engineer")], &[], &mut Parsed::default()).expect("the files beside the flows");
        let started = start(&settings, &beside, &[engineer()]);
        assert_eq!(started.faults, Vec::<String>::new());
        assert_eq!(started.held.len(), 1, "{:?}", started.held);
        assert!(
            started.held[0].starts_with("projects.example: held"),
            "{:?}",
            started.held
        );
        assert!(started.held[0].contains("wf-agents.toml"), "{:?}", started.held);
    }

    // What a project's host needs of its declaration is its declaration's to hold, and the declaration protects itself:
    // a local repository needs the command that checks it, GitHub how its pull requests are merged, and where the
    // declaration is not among the paths it protects, a work may change what names the commands the engine runs
    // without the owner's yes; and a fast workflow given less time than the CI is given to start. A GitHub project that
    // declares no workflows is not held, since none are needed until a test or the check runs.
    #[test]
    fn a_declaration_lacking_what_the_projects_host_needs_or_not_protecting_itself_holds_its_project() {
        let dir = tempfile::tempdir().expect("a directory");
        let mut settings = settings(dir.path());
        let good = declaration();
        let unprotected = good.replace("\"wf-agents.toml\", ", "");
        assert_ne!(unprotected, good, "the declaration lists itself as protected");
        with_project(
            &mut settings,
            dir.path(),
            "nolocal",
            Some(&without_tables(&good, &["[local]"])),
            false,
        );
        with_project(
            &mut settings,
            dir.path(),
            "nopull",
            Some(&without_tables(&good, &["[pull_request]"])),
            true,
        );
        with_project(&mut settings, dir.path(), "unprotected", Some(&unprotected), false);
        // A GitHub project that declares no workflows, neither the fast and the full nor a measurement's, is carried.
        let ci: Vec<&str> = good
            .lines()
            .map(str::trim_end)
            .filter(|line| *line == "[ci]" || line.starts_with("[ci."))
            .collect();
        let no_ci = without_tables(&good, &ci);
        with_project(&mut settings, dir.path(), "noci", Some(&no_ci), true);
        // A fast workflow given less time than the CI is given to start (the settings' `github.start_minutes`, 10 for a
        // project that names none) is held; one given exactly that time is carried. The first `too_long` of the
        // declaration is the fast workflow's.
        let first = good.find("too_long = \"25m\"").expect("the declaration gives a time");
        assert!(good.find("[ci.fast]").unwrap() < first && first < good.find("[ci.full]").unwrap());
        let fast_limit = |limit: &str| good.replacen("too_long = \"25m\"", &format!("too_long = \"{limit}\""), 1);
        with_project(&mut settings, dir.path(), "short", Some(&fast_limit("5m")), true);
        with_project(&mut settings, dir.path(), "exact", Some(&fast_limit("10m")), true);
        let beside =
            beside(&[flows().join("engineer")], &[], &mut Parsed::default()).expect("the files beside the flows");
        let started = start(&settings, &beside, &[engineer()]);
        assert_eq!(started.faults, Vec::<String>::new());
        let names: Vec<&str> = started
            .held
            .iter()
            .map(|line| &line[..line.find(": ").unwrap()])
            .collect();
        assert_eq!(
            names,
            [
                "projects.nolocal",
                "projects.nopull",
                "projects.short",
                "projects.unprotected"
            ],
            "{:?}",
            started.held
        );
        assert!(started.held[0].contains("has no [local]"), "{:?}", started.held);
        assert!(started.held[1].contains("has no [pull_request]"), "{:?}", started.held);
        assert!(
            started.held[2].contains(
                "[ci.fast] too_long is less than the 10 minutes the settings give the CI to start \
                 (github.start_minutes)"
            ),
            "{:?}",
            started.held
        );
        assert!(
            started.held[3].contains("[protected] paths must hold wf-agents.toml itself"),
            "{:?}",
            started.held
        );
    }

    // The flows given are beside one directory, whose files every flow shares; flows from two are refused.
    #[test]
    fn flows_from_more_than_one_directory_are_refused() {
        let read = beside(
            &[flows().join("engineer"), flows().join("deliver")],
            &[],
            &mut Parsed::default(),
        )
        .expect("one directory");
        assert_eq!(read.root, std::fs::canonicalize(flows()).unwrap());
        let other = tempfile::tempdir().expect("a directory");
        std::fs::create_dir_all(other.path().join("elsewhere")).unwrap();
        let refused = beside(
            &[flows().join("engineer"), other.path().join("elsewhere")],
            &[],
            &mut Parsed::default(),
        )
        .expect_err("refused");
        assert!(
            refused.starts_with("the flows are in more than one directory"),
            "{refused}"
        );
    }

    // The engine reads what is beside the flows once for the flows that were read with the same files, however many it
    // starts with, and again only for a flow read with others: two flows of the repository hold one read, and one that
    // holds an edited file another. Fails where a flow is read again for what it holds the same of.
    #[test]
    fn what_is_beside_the_flows_is_read_once_for_the_flows_that_hold_the_same_files() {
        let mut parsed = Parsed::default();
        let dirs = [flows().join("engineer"), flows().join("deliver")];
        for dir in &dirs {
            let source = flow::read(dir).expect("the flow is read");
            let words = parsed.of_source(dir, &source).expect("the directory is named");
            assert!(words.is_ok(), "{words:?}");
        }
        assert_eq!(parsed.0.len(), 1);
        let source = flow::read(&dirs[0]).expect("the flow is read");
        let mut edited = source.clone();
        (edited.files.get_mut("../agents/waits.toml"))
            .expect("the source holds the file")
            .push_str("\n# edited\n");
        parsed.of_source(&dirs[0], &edited).expect("the directory is named");
        assert_eq!(parsed.0.len(), 2);
        parsed.of_source(&dirs[0], &source).expect("the directory is named");
        assert_eq!(parsed.0.len(), 2);
    }

    // What the engine says to every agent is read from the files the flows were compiled from, which each flow's version
    // keeps, and not from the directory again: a word changed in the held files is the one said, and the directory is as
    // it was. Fails where `beside` reads the disk once the flows compiled.
    #[test]
    fn what_is_beside_the_flows_is_read_from_the_files_the_flows_were_compiled_from() {
        let mut compiled = engineer();
        let path = "../agents/return/sent_back.toml";
        let (_, text) = compiled
            .files
            .iter_mut()
            .find(|(p, _)| p == path)
            .expect("the version keeps the file");
        let old = "heading = \"## What you returned was sent back\"";
        assert!(text.contains(old), "the heading is written as the test expects");
        *text = text.replace(old, "heading = \"## Sent back once\"");
        let read = beside(&[flows().join("engineer")], &[compiled], &mut Parsed::default())
            .expect("the files beside the flows");
        assert_eq!(read.sent_back.heading, "## Sent back once");
        let on_disk =
            beside(&[flows().join("engineer")], &[], &mut Parsed::default()).expect("the files beside the flows");
        assert_eq!(on_disk.sent_back.heading, "## What you returned was sent back");
    }

    // Every flow is beside the same files: flows compiled with different ones are refused, naming the two. Fails where
    // the files of the first flow are taken for all.
    #[test]
    fn flows_compiled_with_different_files_beside_them_are_refused() {
        let (first, mut second) = (engineer(), engineer());
        second.name = "other".to_string();
        let (_, text) = (second.files.iter_mut())
            .find(|(p, _)| p == "../agents/waits.toml")
            .expect("the version keeps the file");
        text.push_str("\n# edited\n");
        let refused =
            beside(&[flows().join("engineer")], &[first, second], &mut Parsed::default()).expect_err("refused");
        assert!(refused.contains("engineer") && refused.contains("other"), "{refused}");
        assert!(refused.contains("different files"), "{refused}");
    }

    // As the engine starts, the sample's installation, on the local repository with no fast CI, carries the engineer's
    // flow out with nothing wrong. What the texts sent to the agents lack is a fault of the flow's, whatever the
    // project, and keeps the engine from starting, said with what the acts need: here a place no one fills in the
    // heading of the project's files, for every line. What main lacks of the project's files is the project's: the
    // tree's rules not on main hold the project, and the flow's faults are said all the same.
    #[test]
    fn the_start_says_every_fault_of_the_prompts_and_holds_the_project_that_lacks_a_file() {
        let dir = tempfile::tempdir().expect("a directory");
        let settings = settings(dir.path());
        let mut beside =
            beside(&[flows().join("engineer")], &[], &mut Parsed::default()).expect("the files beside the flows");
        let compiled = [engineer()];
        let started = start(&settings, &beside, &compiled);
        assert_eq!(
            (started.faults, started.held),
            (Vec::<String>::new(), Vec::<String>::new())
        );
        // The program the installation names is refused as an entry is, so that one holding a `*` would refuse more than
        // it names: the start is kept from going on, and says the setting.
        let mut starred = settings.clone();
        (starred.agents.programs.get_mut("claude").expect("the sample's program")).command = "co*dex".to_string();
        let started = start(&starred, &beside, &compiled);
        assert_eq!(started.faults.len(), 1, "{:?}", started.faults);
        assert!(
            started.faults[0].starts_with("agents.programs.claude.command: "),
            "{:?}",
            started.faults
        );
        beside.session.heading = "# `{path}` {where}\n\n{text}".to_string();
        let mut lines: Vec<&str> = compiled[0].cells.iter().filter_map(|c| c.line.as_deref()).collect();
        lines.sort();
        lines.dedup();
        let started = start(&settings, &beside, &compiled);
        assert_eq!(started.faults.len(), lines.len(), "{:?}", started.faults);
        assert!(
            (started.faults.iter())
                .all(|f| f.ends_with("flow/agents/session.toml: the engine fills no place `{where}`")),
            "{:?}",
            started.faults
        );
        assert_eq!(started.held, Vec::<String>::new(), "the flow's fault holds no project");
        let repo = &settings.projects["example"].repo;
        git(repo, &["rm", "-q", "design/constitution.md"]);
        git(repo, &["commit", "-q", "-m", "No constitution"]);
        let started = start(&settings, &beside, &compiled);
        assert_eq!(started.faults.len(), lines.len(), "{:?}", started.faults);
        assert_eq!(started.held.len(), 1, "{:?}", started.held);
        assert!(
            started.held[0].starts_with("projects.example: held")
                && started.held[0].contains(
                    "wf-agents.toml: the file constitution, design/constitution.md, is not on main, \
                     refs/heads/main, where works branch from"
                ),
            "{:?}",
            started.held
        );
    }

    /// Every flow the repository defines, each compiled as `wf-agents run` compiles it, with the directories they are
    /// in, in the order of their names.
    fn every_flow() -> (Vec<PathBuf>, Vec<Compiled>) {
        let mut dirs: Vec<PathBuf> = (std::fs::read_dir(flows()).expect("the flows are listed"))
            .map(|entry| entry.expect("an entry of the flows").path())
            .filter(|dir| dir.join(flow::FLOW_FILE).is_file())
            .collect();
        dirs.sort();
        let compiled = (dirs.iter())
            .map(|dir| {
                let source = flow::read(dir).expect("the flow is read");
                flow::compile(&source, &has(dir, &source))
                    .unwrap_or_else(|faults| panic!("{}: {faults:?}", dir.display()))
            })
            .collect();
        (dirs, compiled)
    }

    // The real carriers carry every flow the repository defines, the architect's among them: as the engine starts with
    // the sample's settings on a project whose main holds this repository's declaration, nothing is wrong with any flow
    // for the acts (`carry::faults`: the choice of each act's cell, what the act `adopt` needs of its cell, and what a
    // flow whose work follows main needs) or with the texts its agents are sent, and no project is held. The tests that
    // start the program with every flow give it a script, with which the start does not ask the carriers' check. Fails
    // where a flow the repository defines would keep the real engine from starting.
    #[test]
    fn the_real_carriers_carry_every_flow_the_repository_defines() {
        let dir = tempfile::tempdir().expect("a directory");
        let settings = settings(dir.path());
        let (dirs, compiled) = every_flow();
        let cells = || compiled.iter().flat_map(|flow| flow.cells.iter());
        assert!(
            cells().any(|cell| cell.follows_main) && cells().any(|cell| cell.act.as_deref() == Some("adopt")),
            "a flow whose work follows main and a cell of the act adopt are among those checked"
        );
        let beside = beside(&dirs, &compiled, &mut Parsed::default()).expect("the files beside the flows");
        for flow in &compiled {
            let faults = carry::faults(flow, &beside.acts.check.values);
            assert_eq!(faults, Vec::<String>::new(), "{}", flow.name);
        }
        let started = start(&settings, &beside, &compiled);
        assert_eq!(
            (started.faults, started.held),
            (Vec::<String>::new(), Vec::<String>::new())
        );
    }

    // Each line of every flow the repository defines has its form of return and its system prompt made as a round of it
    // is begun, from the files beside the flows, this repository's declaration and its own files: the architect's line
    // as every other. Its form holds the tools its flow names and exactly the blocks its cells write; its prompt holds
    // the sets of rules its cells are given and the files of each kind of the design tree's entries its file names,
    // every place filled. The flow crate's own tests make these of the engineer's flow alone. Fails where a line of a
    // flow the repository defines cannot be given its form or its prompt, or is given one without what its definition
    // names.
    #[test]
    fn each_line_of_every_flow_the_repository_defines_has_its_form_and_its_system_prompt_made() {
        use flow::system::Of;
        let (dirs, compiled) = every_flow();
        let beside = beside(&dirs, &compiled, &mut Parsed::default()).expect("the files beside the flows");
        let settings = carry::Settings::read(SAMPLE, &crate::programs()).expect("the sample reads");
        let declaration = flow::agents::Declaration::read(&declaration(), flow::agents::DECLARATION, &beside)
            .expect("the repository's declaration reads");
        let filling = carry::system::filling(&settings, &beside, &declaration);
        // The project's files are this repository's own, read from its checkout as a work's worktree is read.
        let checkout = flows().join("..");
        let read =
            |path: &str| (std::fs::read_to_string(checkout.join(path)).map(Some)).map_err(|e| format!("{path}: {e}"));
        let under = |dir: &str| flow::system::project_files_under(Some(checkout.as_path()), dir);
        let fill = |name: &str| match name {
            "your_line" => Some("What your line may do in the worktree.".to_string()),
            "store" => Some(filling.store.clone()),
            "named_checks" => filling.named_checks.clone(),
            "measure" => filling.measure.clone(),
            _ => None,
        };
        let sorted = |mut names: Vec<String>| {
            names.sort();
            names
        };
        let members = |object: &serde_json::Value| match object {
            serde_json::Value::Object(members) => sorted(members.keys().cloned().collect()),
            _ => Vec::new(),
        };
        let mut made: Vec<(String, String)> = Vec::new();
        for flow in &compiled {
            // Beside its flow's tools, the kind that asks for them holds the fields the flow's files name there.
            let held = |name: &&String| beside.fields[*name].in_flow(flow);
            let beside_requests = beside.returns.form.tools.iter().filter(held).cloned();
            let tools = flow::form::tools(flow);
            let tools = tools.iter().map(|tool| tool.to_string()).chain(beside_requests);
            let tools = sorted(tools.collect());
            for (line, defined) in &flow.lines {
                let at = format!("the flow {}, its line {line}", flow.name);
                let form = flow::form::form(flow, &beside, line).unwrap_or_else(|why| panic!("{at}: {why}"));
                let form: serde_json::Value = serde_json::from_str(&form).expect("the form is JSON");
                let blocks = sorted(flow::form::blocks(flow, line).iter().map(|b| b.to_string()).collect());
                let outputs = &form["properties"]["outcome"]["properties"]["outputs"]["properties"];
                assert_eq!(members(outputs), blocks, "{at}");
                assert_eq!(members(&form["properties"]["tools"]["properties"]), tools, "{at}");
                let of_line =
                    |c: &&flow::CellSpec| c.kind == flow::Kind::Agent && c.line.as_deref() == Some(line.as_str());
                let cell = (flow.cells.iter()).find(of_line).expect("an agent cell is on the line");
                let parts = flow::system::parts(&beside, Some(&declaration), flow, cell, read, under)
                    .unwrap_or_else(|wrong| panic!("{at}: {wrong:?}"));
                let named = |of: Of| -> Vec<String> {
                    (parts.iter())
                        .filter(|part| part.of == of)
                        .map(|part| part.name.clone())
                        .collect()
                };
                assert_eq!(named(Of::Rules), cell.system, "{at}");
                assert_eq!(named(Of::EntryKind), defined.entry_kinds, "{at}");
                for part in parts.iter().filter(|part| part.of == Of::EntryKind) {
                    assert!(!part.pieces.is_empty(), "{at}: the files of {} are given", part.name);
                }
                flow::system::prompt(&parts, &filling.named, fill).unwrap_or_else(|wrong| panic!("{at}: {wrong:?}"));
                made.push((flow.name.clone(), line.clone()));
            }
        }
        let architect = (compiled.iter())
            .find(|flow| flow.name == "architect")
            .expect("the repository defines the architect's flow");
        for line in architect.lines.keys() {
            assert!(
                made.contains(&(architect.name.clone(), line.clone())),
                "{line}: {made:?}"
            );
        }
        assert!(
            architect.lines.values().any(|line| !line.entry_kinds.is_empty()),
            "the architect's line takes kinds of the design tree's entries whole"
        );
    }

    // The page reads a change of the file as the engine reads the file, and runs with the settings the engine read.
    #[test]
    fn the_page_reads_the_settings_as_the_engine_reads_them() {
        let sample = include_str!("../../carry/install.sample.toml");
        let settings = carry::Settings::read(sample, &crate::programs()).expect("the sample reads");
        let install = page_install(PathBuf::from("install.toml"), &settings);
        let running = install.running.get();
        assert_eq!((install.read)(sample), Ok((*running).clone()));
        assert_eq!(running["projects"]["example"]["slots"], 2);
        assert_eq!(
            running["agents"]["subagents"]["most"], 3,
            "a key left out at its default"
        );
        let misspelt = sample.replace("slots = 2", "slots = 2\nslot = 3");
        assert!((install.read)(&misspelt).expect_err("refused").contains("slot"));
        let no_level = sample.replace("highest_level = \"3\"", "highest_level = \"9\"");
        assert_eq!(
            (install.read)(&no_level),
            Err("items.highest_level: there is no level \"9\"".to_string())
        );
    }

    /// A program as the page is given it: its name, whether it reports no cost, the range of the context it compacts at,
    /// and whether it has logins.
    type Facts = (String, bool, (u64, u64), bool);

    // The page offers every program the binary registers, each as the program itself says what it takes, and the
    // engine's reading of the file takes the table of a program the file gave none of as the page writes it: its
    // command, a model and a context for each level and the prices of each model, and refuses one that leaves a model
    // unpriced or names a model the program does not take. Fails where the page is given no program the engine's binary
    // registers, or the reading takes what the program would not.
    #[test]
    fn the_page_offers_every_program_the_engine_knows_and_the_engine_reads_the_table_it_writes_of_one() {
        let sample = include_str!("../../carry/install.sample.toml");
        let settings = carry::Settings::read(sample, &crate::programs()).expect("the sample reads");
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("install.toml");
        std::fs::write(&file, sample).unwrap();
        let install = page_install(file, &settings);
        let page = web::settings::page_of(&install).expect("it is shown");
        let known = crate::programs();
        let facts: Vec<Facts> = (page.programs.iter())
            .map(|p| (p.name.clone(), p.priced, p.compact_range, p.logins))
            .collect();
        let expected: Vec<Facts> = (known.programs())
            .map(|p| {
                (
                    p.name().to_string(),
                    !p.reports_cost(),
                    p.compact_range(),
                    p.logins(p.name()).is_some(),
                )
            })
            .collect();
        assert_eq!(facts, expected, "each program says what it takes");
        assert_eq!(
            (page.programs.iter()).map(|p| p.cache_minutes).collect::<Vec<_>>(),
            (known.programs())
                .map(|p| p.cache_ms().map(|ms| ms / 60_000))
                .collect::<Vec<_>>(),
            "each program says how long it keeps a session in its cache, as the program itself does"
        );
        assert!(
            (page.programs.iter()).any(|p| p.name == "claude" && p.cache_minutes == Some(60)),
            "Claude keeps a session an hour"
        );
        assert_eq!(
            facts.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(),
            ["claude", "codex"],
            "the binary registers both"
        );
        let table = |models: &[(&str, &str)], priced: &[&str]| {
            let mut text = sample.to_string();
            text.push_str("\n[agents.programs.codex]\ncommand = \"codex\"\n\n[agents.programs.codex.models]\n");
            for (level, model) in models {
                text.push_str(&format!("{level} = \"{model}\"\n"));
            }
            text.push_str(
                "\n[agents.programs.codex.efforts]\n1 = \"low\"\n2 = \"medium\"\n3 = \"high\"\n4 = \"xhigh\"\n",
            );
            text.push_str("\n[agents.programs.codex.compact_at]\n1 = 230000\n2 = 230000\n3 = 230000\n4 = 230000\n");
            for model in priced {
                text.push_str(&format!(
                    "\n[agents.programs.codex.prices.\"{model}\"]\ninput = 1.25\ncached = 0.125\noutput = 10.0\n"
                ));
            }
            text
        };
        let models = [
            ("1", "gpt-6-luna"),
            ("2", "gpt-6.1-terra"),
            ("3", "gpt-6.2-sol"),
            ("4", "gpt-6.2-astra"),
        ];
        let all = ["gpt-6-luna", "gpt-6.1-terra", "gpt-6.2-sol", "gpt-6.2-astra"];
        let read = (install.read)(&table(&models, &all)).expect("the table the page writes is read");
        assert_eq!(read["agents"]["programs"]["codex"]["command"], "codex");
        assert_eq!(read["agents"]["programs"]["codex"]["models"]["3"], "gpt-6.2-sol");
        let unpriced = (install.read)(&table(&models, &all[..3])).expect_err("a model with no prices is refused");
        assert!(
            unpriced.contains("gpt-6.2-astra") && unpriced.contains("prices"),
            "{unpriced}"
        );
        let strange = [
            ("1", "not-a-model"),
            ("2", "gpt-6.1-terra"),
            ("3", "gpt-6.2-sol"),
            ("4", "gpt-6.2-astra"),
        ];
        let refused = (install.read)(&table(&strange, &all)).expect_err("a model the program does not take is refused");
        assert!(refused.contains("takes no model named"), "{refused}");
        let low = table(&models, &all).replacen(
            "[agents.programs.codex.compact_at]\n1 = 230000",
            "[agents.programs.codex.compact_at]\n1 = 10",
            1,
        );
        let refused = (install.read)(&low).expect_err("a context outside the range the program compacts at is refused");
        assert!(
            refused.contains("agents.programs.codex.compact_at.1") && refused.contains("compacts a session within"),
            "{refused}"
        );
    }

    // A value the engine reads as the one it runs with is shown with no other beside it, however the file writes it: a
    // whole number for a decimal one, a table written in part; one changed in the file by hand since the engine started
    // is, the slots too, which the engine takes at once only as the page changes them.
    #[test]
    fn the_page_shows_beside_a_key_only_a_value_the_engine_reads_otherwise() {
        let sample = include_str!("../../carry/install.sample.toml")
            .replace("work_budget_usd = 5.0", "work_budget_usd = 5")
            .replace("# subagents = { most = 3 }", "subagents = {}");
        assert!(
            sample.contains("\nsubagents = {}"),
            "the sample's table of subagents is written in part"
        );
        let settings = carry::Settings::read(&sample, &crate::programs()).expect("it reads");
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("install.toml");
        std::fs::write(&file, &sample).unwrap();
        let install = page_install(file.clone(), &settings);
        let differ = |page: &web::settings::SettingsPage| -> Vec<String> {
            let projects = page.projects.iter().flat_map(|p| p.tables.iter());
            (page.tables.iter().chain(projects))
                .flat_map(|t| {
                    (t.keys.iter())
                        .filter(|k| k.written.is_some() && k.running.is_some())
                        .map(move |k| format!("{}.{} runs with {}", t.name, k.key, k.running.as_deref().unwrap_or("")))
                })
                .collect()
        };
        let page = web::settings::page_of(&install).expect("it is shown");
        assert_eq!(page.unreadable, None);
        assert_eq!(differ(&page), Vec::<String>::new());
        std::fs::write(&file, sample.replace("slots = 2", "slots = 3")).unwrap();
        let page = web::settings::page_of(&install).expect("it is shown");
        assert_eq!(differ(&page), ["projects.example.slots runs with 2"]);
    }
}
