//! The hosts smoke: the view, MARGIN and menu hosts of a real book window
//! (scenarios filled by the tasks that deliver each host).

mod dispatch;
mod integrated;
mod margin;
mod views;

/// Runs every host scenario. Prints nothing; a failed check panics.
pub(super) fn run() {
    views::run();
    margin::run();
    dispatch::run();
    integrated::run();
}
