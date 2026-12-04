// What the program says of the commit it was built from. The installation gives it to the build in `WF_BUILD_COMMIT`
// (`wf-agents --version` and the engine's start line say it); the build does not run git, so that nothing here depends
// on the state of the checkout. Shared by the build script and, in the tests, by the program, which hold it to what it
// should say.

/// What the program says where the installation gave no commit.
pub const UNKNOWN: &str = "unknown";

/// The commit the installation gave: the first line of what it gave, trimmed; `unknown` where it gave none, or only
/// white space.
pub fn commit(given: Option<&str>) -> String {
    // default: no commit given is an empty line, which the next lines say as `unknown`.
    let first = given.and_then(|text| text.lines().next()).unwrap_or_default().trim();
    if first.is_empty() {
        UNKNOWN.to_string()
    } else {
        first.to_string()
    }
}
