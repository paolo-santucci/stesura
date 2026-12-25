//! Alignment smoke: the build against the mockups, one module per screen part
//! (spec 6A, lane C). Every check is an assertion and nothing is printed, so
//! the golden output does not change; a failed check panics and fails
//! `--smoke`.

mod corner;
mod navigation;
mod page_text;
mod rename;

/// Runs every alignment scenario.
pub(super) fn run() {
    navigation::run();
    corner::run();
    page_text::run();
    rename::run();
}
