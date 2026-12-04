//! The signals that end the engine in order, each as the real program takes it.

use crate::engine::{Engine, Place, SCRIPT, launches};

// Each of the three signals the engine takes (INT, as a terminal sends it, HUP, as one that hangs up does, and TERM, as
// `launchctl` stops a service) ends the program in order with status 0 and keeps its launch as ended by a signal that
// says which one it was, as the schema describes `launch_ends`: `how` is `Signal` and `why` names the signal. The engine's
// own test sends TERM alone, so that a signal left out of the ones taken, or named as another, passes it. Fails where the
// program is killed by the signal (no exit code), the launch has no end or another end, or the reason names another
// signal.
#[test]
fn each_signal_the_engine_takes_ends_it_in_order_and_is_named_in_the_end_of_its_launch() {
    use rustix::process::Signal;
    for (signal, name) in [(Signal::INT, "INT"), (Signal::HUP, "HUP"), (Signal::TERM, "TERM")] {
        let place = Place::new(SCRIPT);
        let mut engine = Engine::start(&place);
        engine.signal(signal);
        let status = engine.ended();
        assert_eq!(status.code(), Some(0), "{name} ended the program: {status:?}");
        let ended = launches(&place.data());
        assert_eq!(ended.len(), 1, "{name}: {ended:?}");
        assert_eq!(ended[0].1.as_deref(), Some("Signal"), "{name}: {ended:?}");
        let why = ended[0].2.as_deref().unwrap_or_default();
        assert!(why.contains(name), "{name}: the reason names another signal: {why:?}");
        for other in ["INT", "HUP", "TERM"].into_iter().filter(|other| *other != name) {
            assert!(!why.contains(other), "{name}: the reason also names {other}: {why:?}");
        }
    }
}
