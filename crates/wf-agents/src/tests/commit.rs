// The build script's commit code, which the tests of the program hold to what it should do. It is not part of the
// program: the build script compiles the same file, `build_support/commit.rs`.
include!("../../build_support/commit.rs");

mod tests {
    use super::*;

    #[test]
    fn the_commit_given_is_the_commit_said() {
        assert_eq!(commit(Some("0123abc")), "0123abc");
        assert_eq!(commit(Some("  0123abc-dirty \n")), "0123abc-dirty");
        // Only the first line: a command that said more than a commit does not put its words into the version.
        assert_eq!(commit(Some("0123abc\nsomething else")), "0123abc");
    }

    #[test]
    fn no_commit_given_is_said_to_be_unknown() {
        assert_eq!(commit(None), "unknown");
        assert_eq!(commit(Some("")), "unknown");
        assert_eq!(commit(Some("  \n")), "unknown");
    }
}
