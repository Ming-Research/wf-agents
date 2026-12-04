// The build script's migrations code, which the tests of the crate hold to what it should do. It is not part of the
// crate: the build script compiles the same file, `build_support/migrations.rs`.
include!("../../build_support/migrations.rs");
