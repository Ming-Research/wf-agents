//! The owner's page as the program carries it: every file of the page's build (`client/dist`), built in by the build
//! script (`build.rs`). The crate is apart from `web`, which serves the page it is given, so that only what carries
//! the page compiles it and waits for the page's build: the program `wf-agents`, and the tests that hold the page that
//! was built.

include!(concat!(env!("OUT_DIR"), "/page.rs"));
