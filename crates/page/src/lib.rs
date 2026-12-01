//! The owner's page as the program carries it: every file of the page's build (`client/dist`), built in by the build
//! script (`build.rs`). Only the program `wf-agents` depends on this crate, and gives the page to the crate `web`, which
//! serves it: a crate that serves no page compiles without the page's build.
//!
//! A build that is given `WF_BUILD_PAGE=none` carries no page, and says so ([`PAGE`] is none): the program then says it
//! in `wf-agents --version` and to whoever asks it for the page. It is for a test that needs no page, so that the test
//! does not wait for the page's build. A release build refuses it, so the program an installation runs always has the
//! page.

#[cfg(test)]
#[macro_use]
extern crate test_support;

/// The files of a page: the path of each under the page's root, and its bytes.
pub type Files = &'static [(&'static str, &'static [u8])];

/// What the build script made of the build it was asked for: the page's files, or none.
mod built {
    include!(concat!(env!("OUT_DIR"), "/page.rs"));
}

/// The files of the page built in; none where the build was told to carry no page.
pub const PAGE: Option<Files> = built::PAGE;

// The build script's own code, which the tests of the crate hold to what it should do: it is not part of the crate.
#[cfg(test)]
#[path = "../build_support/stamp.rs"]
mod stamp;
#[cfg(test)]
#[path = "../build_support/tree.rs"]
mod tree;
