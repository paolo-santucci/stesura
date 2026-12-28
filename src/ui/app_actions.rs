//! The actions the window has with a book and without: the page profile, full screen,
//! the shortcuts and About (UX-05, UX-07, UX-10, OPT-05), and their entries in the
//! main menu (mockup 12).

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};
use stesura_core::page_look::PageProfile;

use super::about_dialog;
use super::accelerators::SHORTCUTS;
use super::bookshelf;
use super::closing;
use super::error_text;
use super::hosts::menu_host::{table_entry, MenuEntry};
use super::hosts::{BookHosts, Books, HostItem, Owner};
use super::key_caps::KeyGroup;
use super::look;
use super::look_store::LookStore;
use super::preferences::page_page::profile_name;
use super::shortcuts_dialog::{self, ShortcutGroup};
use super::window::Workspace;

/// The target of the profile action for the page that follows the system.
const FOLLOW_SYSTEM: &str = "system";

/// The target of the profile action for `profile`.
fn target_of(profile: Option<PageProfile>) -> &'static str {
    profile.map_or(FOLLOW_SYSTEM, PageProfile::id)
}

/// Adds the actions to `window`, which has them for as long as it lives.
pub(super) fn install(
    window: &adw::ApplicationWindow,
    workspace: &Rc<Workspace>,
    store: &LookStore,
) {
    window.add_action(&full_screen_action(window));
    window.add_action(&profile_action(window, workspace, store));

    let shortcuts = gio::SimpleAction::new("show-shortcuts", None);
    let (weak, weak_window) = (Rc::downgrade(workspace), window.downgrade());
    shortcuts.connect_activate(move |_, _| {
        let (Some(workspace), Some(window)) = (weak.upgrade(), weak_window.upgrade()) else {
            return;
        };
        show_shortcuts(&workspace, &window);
    });
    window.add_action(&shortcuts);

    let about = gio::SimpleAction::new("about", None);
    let (weak, weak_window) = (Rc::downgrade(workspace), window.downgrade());
    about.connect_activate(move |_, _| {
        let (Some(workspace), Some(window)) = (weak.upgrade(), weak_window.upgrade()) else {
            return;
        };
        let dialog = about_dialog::build();
        // It opens from the menu, whose button would have the focus after it: the
        // author goes back to the text (NAT-04).
        if let Some(shell) = workspace.shell.borrow().as_ref() {
            shell.navigation().watch_dialog(dialog.upcast_ref());
        }
        dialog.present(Some(&window));
    });
    window.add_action(&about);
}

/// `win.fullscreen`: a switch whose state is that of the window, which the window
/// manager can change too.
fn full_screen_action(window: &adw::ApplicationWindow) -> gio::SimpleAction {
    let state = window.is_fullscreen().to_variant();
    let action = gio::SimpleAction::new_stateful("fullscreen", None, &state);
    let weak = window.downgrade();
    action.connect_activate(move |_, _| {
        if let Some(window) = weak.upgrade() {
            window.set_fullscreened(!window.is_fullscreen());
        }
    });
    let follower = action.clone();
    window.connect_fullscreened_notify(move |window| {
        follower.set_state(&window.is_fullscreen().to_variant());
    });
    action
}

/// `win.page-profile`: a radio action whose state follows the look in use.
fn profile_action(
    window: &adw::ApplicationWindow,
    workspace: &Rc<Workspace>,
    store: &LookStore,
) -> gio::SimpleAction {
    let action = gio::SimpleAction::new_stateful(
        "page-profile",
        Some(glib::VariantTy::STRING),
        &target_of(look::current().device.profile).to_variant(),
    );
    let (weak, store) = (Rc::downgrade(workspace), store.clone());
    action.connect_activate(move |_, target| {
        let Some(id) = target.and_then(|target| target.str()) else {
            return;
        };
        let profile = PageProfile::from_id(id);
        if profile.is_none() && id != FOLLOW_SYSTEM {
            return;
        }
        let stored = store.change_device(|look| look.profile = profile);
        if let (Err(error), Some(workspace)) = (stored, weak.upgrade()) {
            let toast = adw::Toast::builder()
                .title(error_text::message(&error))
                .use_markup(false)
                .build();
            workspace.toasts.add_toast(toast);
        }
    });
    let follower = action.clone();
    look::connect_changed(window, move |_| {
        follower.set_state(&target_of(look::current().device.profile).to_variant());
    });
    action
}

/// Whether `window`, or its application, has the action `name` now. A feature or a page
/// that is not there has none, so no list shows a dead key.
pub(super) fn is_offered(window: &adw::ApplicationWindow, name: &str) -> bool {
    match name.split_once('.') {
        Some(("win", own)) => window.lookup_action(own).is_some(),
        Some(("app", own)) => window
            .application()
            .is_some_and(|app| app.lookup_action(own).is_some()),
        // GTK gives it to every window and lists it nowhere.
        _ if name == closing::CLOSE_WINDOW => true,
        _ => false,
    }
}

/// The shortcuts that work now and the other keys of the open book, for the Shortcuts page of Preferences.
pub(super) fn offered_shortcuts(
    workspace: &Workspace,
    window: &adw::ApplicationWindow,
) -> (Vec<ShortcutGroup>, Vec<KeyGroup>) {
    let shell = workspace.shell.borrow();
    let extras = shell
        .as_ref()
        .map(|shell| shell.navigation().extra_shortcuts());
    let keys = shell.as_ref().map(|shell| shell.navigation().key_groups());
    // Without a book open the bookshelf is on screen.
    let extras = extras.unwrap_or_else(bookshelf::keys::shortcuts);
    // The table is checked by its tests; a fault here is a build error.
    let groups =
        shortcuts_dialog::visible_rows(SHORTCUTS, &extras, &|name| is_offered(window, name))
            .unwrap_or_else(|fault| {
                eprintln!("shortcuts page: {fault:?}");
                Vec::new()
            });
    (groups, keys.unwrap_or_default())
}

/// The shortcuts of what is on screen: those of the open book, or those the window has
/// beside the shelf.
fn show_shortcuts(workspace: &Workspace, window: &adw::ApplicationWindow) {
    let navigation = workspace
        .shell
        .borrow()
        .as_ref()
        .map(|shell| Rc::clone(shell.navigation()));
    if let Some(navigation) = navigation {
        navigation.show_shortcuts();
        return;
    }
    match shortcuts_dialog::build(
        SHORTCUTS,
        &bookshelf::keys::shortcuts(),
        Vec::new(),
        &|name| is_offered(window, name),
    ) {
        Ok(dialog) => dialog.present(Some(window)),
        // The table is checked by its tests; a fault here is a build error.
        Err(fault) => eprintln!("shortcuts dialog: {fault:?}"),
    }
}

/// Puts the entries of the shell into the main menu of a book that opens. A refused
/// entry is logged and never stops the book from opening.
pub(super) fn contribute(hosts: &BookHosts) {
    let profile = |profile: Option<PageProfile>, order, label| MenuEntry {
        id: target_of(profile),
        owner: Owner::Shell,
        order,
        label,
        action: "win.page-profile",
        target: Some(target_of(profile)),
        accelerator: None,
        hide_when_disabled: false,
        books: Books::Any,
    };
    let paper = || profile_name(Some(PageProfile::Paper));
    let night = || profile_name(Some(PageProfile::Night));
    let light = || profile_name(Some(PageProfile::Light));
    let entries = [
        ("page", profile(None, 0, || profile_name(None))),
        ("page", profile(Some(PageProfile::Paper), 10, paper)),
        ("page", profile(Some(PageProfile::Night), 20, night)),
        ("page", profile(Some(PageProfile::Light), 30, light)),
        ("view", table_entry(SHORTCUTS, "win.fullscreen", 900, false)),
        ("app", table_entry(SHORTCUTS, "win.preferences", 0, false)),
        (
            "app",
            table_entry(SHORTCUTS, "win.show-shortcuts", 10, false),
        ),
        ("app", table_entry(SHORTCUTS, "win.about", 20, false)),
    ];
    for (section, entry) in entries {
        let id = entry.id;
        let slot = format!("main-menu.{section}");
        if let Err(fault) = hosts.register(&slot, HostItem::Menu(entry)) {
            glib::g_warning!("stesura", "{id} could not join the main menu: {fault:?}");
        }
    }
}

/// The button that leaves full screen, for the end of a header bar. It is there only
/// in full screen, where the window has no other sign of the way out.
pub(super) fn leave_full_screen_button() -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name("view-restore-symbolic")
        .tooltip_text(gettext("Leave Fullscreen"))
        .action_name("win.fullscreen")
        .visible(false)
        .build();
    button.update_property(&[gtk::accessible::Property::Label(&gettext(
        "Leave Fullscreen",
    ))]);
    button.connect_root_notify(|button| {
        if let Some(window) = button.root().and_downcast::<gtk::Window>() {
            window
                .bind_property("fullscreened", button, "visible")
                .sync_create()
                .build();
        }
    });
    button
}
