//! The hosts smoke: the view, MARGIN and menu hosts of a real book window
//! (scenarios filled by the tasks that deliver each host).

mod dispatch;
mod integrated;
mod margin;
mod pages;
mod row_menu;
mod views;

/// Runs every host scenario, then prints one line. A failed check panics.
pub(super) fn run() {
    super::launch::assert_lookup_never_falls_back();
    views::run();
    margin::run();
    pages::run();
    dispatch::run();
    integrated::run();
    println!(
        "Shell hosts: views, MARGIN sections and menus register by id and order, and nothing shows while empty"
    );
}
