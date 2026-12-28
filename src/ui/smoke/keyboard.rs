//! The `--keyboard-smoke` mode: the real window on a synthetic library, with a
//! line-oriented report of the effect of each key, read by
//! `tests/keyboard_smoke.py` (spec 5.3).
//!
//! The report channel is installed only by [`run`]. In every other mode
//! [`report`] does nothing.

use super::failure::write_text_intent;
use crate::ui::accelerators::SHORTCUTS;
use crate::ui::closing;
use crate::ui::window::{build_window, Workspace};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::fmt;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::rc::Rc;
use stesura_core::features::FeatureRegistry;
use stesura_core::storage::Library;

/// The widget names a `focus` line may carry.
const FOCUS_NAMES: &[&str] = &[
    "new-book",
    "new-screenplay",
    "book-tile",
    "recovery-tile",
    "library-search",
    "recover",
    "cancel-recovery",
    "editor",
    // The text in one of the page views.
    "pages",
    "banner-action",
    "library-button",
    // The entry of the text's menu for the word it opened at.
    "word-menu",
    // The popover hangs from the header, whose name its entry must not take.
    "go-to",
    // The popover of Goals and Sprints hangs from the corner status.
    "goals",
    // The two fields of Find and Replace.
    "find-field",
    "replace-field",
    // The views besides the page, and the popover that edits a short note.
    "notes-page",
    "structure-page",
    "darlings-page",
    "snapshot-page",
    "note-popover",
    "footnote-popover",
    "preview-page",
    // A bound shelf: its tile, the pages in its dialog, and the rest of the dialog.
    "volume-tile",
    "volume-pages",
    "volume-dialog",
    // The F6 regions of the project window (spec 5.1.11, bible 6.1). Their
    // widgets have no name of their own: `name_regions` gives them one.
    "corner-status",
    "book-pane",
    "margin-pane",
    "header-bar",
];

/// The `focus` name of a control inside the MARGIN pane, such as a section row.
/// No widget carries this name: `report_focus` derives it.
const MARGIN_SECTION_FOCUS: &str = "margin-section";
/// What the report names an entry of the menu of the text.
const TEXT_MENU_FOCUS: &str = "text-menu";

thread_local! {
    /// The open report file. Only the GTK main thread writes it.
    static SINK: RefCell<Option<File>> = const { RefCell::new(None) };
    /// The workspace of the run. The window's signal handlers hold it only
    /// weakly, so the run keeps the owner here until the process ends.
    static WORKSPACE: RefCell<Option<Rc<Workspace>>> = const { RefCell::new(None) };
}

/// The save and recovery states a `status` line can name.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) enum Status {
    Unsaved,
    Saved,
    NotSaved,
    RecoveryRequired,
    Recovered,
    RecoveryPostponed,
}

/// One report line. No value is translated, so the report does not depend on
/// the locale.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) enum Line<'a> {
    Ready,
    Focus(&'a str),
    FocusVisible(bool),
    Page(&'a str),
    Books(usize),
    Status(Status),
    Action(&'a str),
    /// The items of a menu that just opened, see [`menu_items`].
    Menu(&'a str),
    /// The widget type of a control in the tree dump that has no accessible
    /// name, see [`report_unnamed`] (NFR-01).
    Unnamed(&'a str),
}

impl fmt::Display for Line<'_> {
    /// `<kind> <value>` and a newline; `ready` has no value.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Ready => f.write_str("ready\n"),
            Self::Focus(name) => writeln!(f, "focus {name}"),
            Self::FocusVisible(visible) => writeln!(f, "focus-visible {visible}"),
            Self::Page(name) => writeln!(f, "page {name}"),
            Self::Books(count) => writeln!(f, "books {count}"),
            Self::Status(status) => {
                let value = match status {
                    Status::Unsaved => "unsaved",
                    Status::Saved => "saved",
                    Status::NotSaved => "not-saved",
                    Status::RecoveryRequired => "recovery-required",
                    Status::Recovered => "recovered",
                    Status::RecoveryPostponed => "recovery-postponed",
                };
                writeln!(f, "status {value}")
            }
            Self::Action(name) => writeln!(f, "action {name}"),
            Self::Menu(items) => writeln!(f, "menu {items}"),
            Self::Unnamed(kind) => writeln!(f, "unnamed {kind}"),
        }
    }
}

/// Appends `line` to the report with one write and a flush. Does nothing outside
/// the keyboard smoke. A failed write is told on stderr; the script then times
/// out on the missing line.
pub(in crate::ui) fn report(line: Line<'_>) {
    SINK.with_borrow_mut(|sink| {
        let Some(file) = sink else {
            return;
        };
        let text = line.to_string();
        if let Err(error) = file.write_all(text.as_bytes()).and_then(|()| file.flush()) {
            eprintln!("{error}");
        }
    });
}

/// Seeds a synthetic library in `library_dir`, shows the real window and writes
/// the report to `report_file` until the window is closed.
///
/// # Errors
/// `library_dir` or `report_file` already exists, so that no real library or
/// file is ever touched, or the library cannot be seeded or opened.
pub fn run(library_dir: &Path, report_file: &Path) -> Result<(), Box<dyn std::error::Error>> {
    // Fails on anything already there, before a byte is written.
    fs::create_dir(library_dir)?;
    let library = Library::open(library_dir)?;
    seed(&library, library_dir)?;
    let file = File::options()
        .write(true)
        .create_new(true)
        .open(report_file)?;
    SINK.set(Some(file));
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.KeyboardSmoke")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    closing::install(&app);
    app.connect_activate(move |app| {
        let (window, state) = build_window(app, library.clone());
        observe(&window, &state);
        WORKSPACE.set(Some(state));
        glib::idle_add_local_once(|| report(Line::Ready));
    });
    app.run_with_args(&["stesura"]);
    Ok(())
}

/// One healthy book and one with an interrupted save. Every compiled-in feature
/// is enabled, so that the keys of its actions can be driven.
fn seed(library: &Library, root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    library.create("Healthy", "it-IT")?;
    let book = library.create("Interrupted", "it-IT")?;
    let directory = root.join("books").join(book.manifest.book.id.to_string());
    let chapter = &book.manifest.chapters[0];
    let before = fs::read_to_string(directory.join(&chapter.file))?;
    write_text_intent(&directory, chapter.id, &before, "Recuperato.\n")?;
    enable_features(library)?;
    Ok(())
}

/// Writes `library.toml` only when the build has a feature to enable.
fn enable_features(library: &Library) -> Result<(), Box<dyn std::error::Error>> {
    let registry = FeatureRegistry::compiled();
    if registry.descriptors().is_empty() {
        return Ok(());
    }
    let mut state = library.library_state()?;
    // Every compiled-in ID is known to the registry that lists it.
    for feature in registry.descriptors() {
        state.features_mut().set(&registry, feature.id, true)?;
    }
    library.save_library_state(&mut state)?;
    Ok(())
}

/// Reports `action win.<name>` after each activation of an action of the
/// shortcut table (spec 5.1.11), so that a line proves the key had its effect.
///
/// The book's actions come and go with the book, so the hook follows the
/// window's action map: it is connected to every action already there and to
/// each one added later. A disabled action is not activated and reports nothing.
fn report_actions(window: &adw::ApplicationWindow) {
    for name in window.list_actions() {
        hook_action(window, &name);
    }
    window.connect_action_added(None, hook_action);
}

/// The window actions the keys drive that the shortcut table does not list:
/// the view host owns `win.show-view` and its Primary+digit accelerators, the page
/// host `win.page-layout`, which is in the main menu, the status host `win.goals`, and
/// the context menu of the text has the commands of a misspelled word. The key of a
/// footnote belongs to its module.
const EXTRA_REPORTED_ACTIONS: &[&str] = &[
    "win.show-view",
    "win.page-layout",
    "win.goals",
    "win.footnote",
    "win.replace-misspelling",
    "win.add-personal-word",
    "win.remove-personal-word",
];

/// The `action` line name of the window action `name`: the table's full name,
/// or the extra one, or nothing for an action no key reaches.
fn reported_action(name: &str) -> Option<&'static str> {
    SHORTCUTS
        .iter()
        .map(|entry| entry.action)
        .chain(EXTRA_REPORTED_ACTIONS.iter().copied())
        .find(|full| full.strip_prefix("win.") == Some(name))
}

/// Connects the report line to the action `name` of `window` when the shortcut
/// table or the extra list names it. The line is written after the action's own handler ran,
/// because that handler was connected first.
fn hook_action(window: &adw::ApplicationWindow, name: &str) {
    let Some(full) = reported_action(name) else {
        return;
    };
    let Some(action) = window
        .lookup_action(name)
        .and_then(|action| action.downcast::<gio::SimpleAction>().ok())
    else {
        return;
    };
    // The line is written once the main loop has run what the action queued (a chapter
    // command runs from an idle callback and only then refreshes the sensitivity of
    // the other actions), so the next key meets the state the author would see.
    action.connect_activate(move |_, _| {
        glib::idle_add_local_full(glib::Priority::LOW, move || {
            report(Line::Action(full));
            glib::ControlFlow::Break
        });
    });
}

/// Gives the widgets of the F6 regions the names `FOCUS_NAMES` lists, while a
/// book is open. Setting a name again is harmless.
fn name_regions(state: &Workspace) {
    let Some(editor) = state.current.borrow().clone() else {
        return;
    };
    let page = editor.page();
    // The status label on screen carries the name; the other one may keep an old one.
    if let Some(label) = page.project.visible_status() {
        label.set_widget_name("corner-status");
    }
    // The primary button of the save banner lives inside AdwBanner, which offers no
    // handle to it: find the first button below the banner and name it.
    let mut pending = page.banner.widget().first_child();
    while let Some(widget) = pending {
        if widget.is::<gtk::Button>() {
            widget.set_widget_name("banner-action");
            break;
        }
        pending = widget
            .first_child()
            .or_else(|| widget.next_sibling())
            .or_else(|| {
                std::iter::successors(widget.parent(), |parent| parent.parent())
                    .take_while(|ancestor| {
                        *ancestor != *page.banner.widget().upcast_ref::<gtk::Widget>()
                    })
                    .find_map(|ancestor| ancestor.next_sibling())
            });
    }
    page.book_pane.widget().set_widget_name("book-pane");
    page.margin_pane.widget().set_widget_name("margin-pane");
    page.project.header().set_widget_name("header-bar");
    observe_menus(page);
}

/// The widget names that mark a popover whose `show` already reports its menu.
const MAIN_MENU_POPOVER: &str = "main-menu-popover";
const ROW_MENU_POPOVER: &str = "row-menu-popover";

/// The actions of `model` in display order, comma separated, each followed by `!`
/// when `is_enabled` says no: a disabled item is skipped by the arrow keys, and
/// an item hidden while disabled is not in the menu at all, so both count the
/// same for the script that presses Down to reach an item.
///
/// Sections are walked in place, so the order is the one the author sees. A submenu
/// is one item, written `[`; its own items follow it, up to a `]`.
fn menu_items(model: &gio::MenuModel, is_enabled: &dyn Fn(&str) -> bool) -> String {
    let mut items = Vec::new();
    // Depth-first over the model: an item is either an action or a link to a
    // section whose items are listed where the section sits.
    let mut pending = vec![(model.clone(), 0)];
    let mut submenus: Vec<gio::MenuModel> = Vec::new();
    while let Some((menu, index)) = pending.pop() {
        if index >= menu.n_items() {
            if submenus.last() == Some(&menu) {
                submenus.pop();
                items.push("]".to_owned());
            }
            continue;
        }
        pending.push((menu.clone(), index + 1));
        if let Some(section) = menu.item_link(index, "section") {
            pending.push((section, 0));
        } else if let Some(submenu) = menu.item_link(index, "submenu") {
            items.push("[".to_owned());
            submenus.push(submenu.clone());
            pending.push((submenu, 0));
        } else if let Some(action) = menu
            .item_attribute_value(index, "action", None)
            .and_then(|value| value.str().map(str::to_owned))
        {
            let enabled = is_enabled(&action);
            items.push(format!("{action}{}", if enabled { "" } else { "!" }));
        }
    }
    items.join(",")
}

/// Reports `menu <items>` each time `popover` is shown, once per popover.
///
/// The window's actions decide each item's state when the popover opens, which
/// is when the author sees it, so a chapter command that was disabled by the
/// caret position is marked.
fn report_menu_on_show(popover: &gtk::Popover, model: gio::MenuModel, name: &str) {
    if popover.widget_name() == name {
        return;
    }
    popover.set_widget_name(name);
    popover.connect_show(move |popover| {
        let Some(window) = popover.root().and_downcast::<adw::ApplicationWindow>() else {
            return;
        };
        let enabled = |full: &str| {
            full.strip_prefix("win.").is_some_and(|action| {
                gio::prelude::ActionGroupExt::is_action_enabled(&window, action)
            })
        };
        report(Line::Menu(&menu_items(&model, &enabled)));
        report_unnamed(popover.upcast_ref());
    });
}

/// The first descendant of `root` (depth-first, `root` itself excluded) of type `T`
/// that `accept` takes. Popovers parented to a widget are among its children.
fn find_descendant<T: IsA<gtk::Widget>>(
    root: &gtk::Widget,
    accept: &dyn Fn(&T) -> bool,
) -> Option<T> {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = widget.downcast_ref::<T>().filter(|found| accept(found)) {
            return Some(found.clone());
        }
        if let Some(found) = find_descendant(&widget, accept) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// Hooks the report of the main menu and of the row menu of the open book.
fn observe_menus(page: &crate::ui::book_editor::Page) {
    let main_menu =
        find_descendant::<gtk::MenuButton>(page.project.header().upcast_ref(), &|button| {
            button.widget_name() == "main-menu"
        });
    if let Some((popover, model)) =
        main_menu.and_then(|button| Some((button.popover()?, button.menu_model()?)))
    {
        report_menu_on_show(&popover, model, MAIN_MENU_POPOVER);
    }
    let row_menu = find_descendant::<gtk::PopoverMenu>(page.book_pane.widget(), &|_| true);
    if let Some(popover) = row_menu {
        let model = page.book_pane.row_menu_host().model().clone();
        report_menu_on_show(popover.upcast_ref(), model.upcast(), ROW_MENU_POPOVER);
    }
}

/// Connects the signals that report focus, page, action and button effects.
fn observe(window: &adw::ApplicationWindow, state: &Rc<Workspace>) {
    report_actions(window);
    // The window may already hold the focus given while it was built.
    report_focus(window.upcast_ref(), state);
    let weak = Rc::downgrade(state);
    window.connect_notify_local(Some("focus-widget"), move |window, _| {
        if let Some(state) = weak.upgrade() {
            report_focus(window.upcast_ref(), &state);
        }
    });
    // GTK turns the focus ring on when the key is released, which is after the
    // focus has moved.
    window.connect_focus_visible_notify(|window| {
        if let Some(focused) = gtk::prelude::GtkWindowExt::focus(window) {
            report(Line::FocusVisible(shows_focus(&focused)));
        }
    });
    let weak = Rc::downgrade(state);
    state.stack.connect_visible_child_name_notify(move |stack| {
        if let Some(name) = stack.visible_child_name() {
            report(Line::Page(&name));
        }
        // The book is not yet the open one here, nor when its text takes the focus. A
        // key that opens a menu may be the first thing that happens in it.
        let weak = weak.clone();
        glib::idle_add_local_once(move || {
            if let Some(state) = weak.upgrade() {
                name_regions(&state);
            }
        });
    });
    let buttons = [
        &state.shelf.recovery.cancel,
        &state.shelf.recovery.confirm,
        &state.back,
    ];
    // The buttons reached by a mnemonic report that they ran.
    for button in buttons {
        button.connect_clicked(|button| report(Line::Action(&button.widget_name())));
    }
}

/// The widget types of the controls the tree dump checks for an accessible
/// name: buttons, the buttons of the view switcher, and the items of a popover
/// menu, which GTK builds as `GtkModelButton`.
const NAMED_CONTROLS: &[&str] = &[
    "GtkButton",
    "GtkToggleButton",
    "GtkMenuButton",
    "GtkModelButton",
    "AdwViewSwitcherButton",
];

/// The parents of buttons that GTK and libadwaita create and name themselves
/// (the window buttons, the back button, the toggle inside a menu button, the
/// gizmo around the sidebar toggle, the close button of a dialog sheet): the dump checks the controls Stesura adds,
/// and the menu button around such a toggle has its own name.
const LIBRARY_PARTS: &[&str] = &[
    "GtkWindowControls",
    "AdwBackButton",
    "GtkMenuButton",
    "AdwGizmo",
    "AdwSheetControls",
    // Its two buttons change the value of the field, which has the name.
    "GtkSpinButton",
];

/// The string property `name` of `widget`, when its class has one and it is set.
fn text_property(widget: &gtk::Widget, name: &str) -> Option<String> {
    let spec = widget.find_property(name)?;
    if spec.value_type() != String::static_type() {
        return None;
    }
    widget
        .property_value(name)
        .get::<Option<String>>()
        .ok()
        .flatten()
        .filter(|text| !text.is_empty())
}

/// Whether `widget` has a name an assistive technology can speak: a switch row
/// needs its title; a button needs a label, a tooltip (the shell sets the
/// accessible label and the tooltip together on its icon-only buttons) or a
/// label inside it.
///
/// GTK has no public getter for an accessible label set with
/// `update_property`, so those controls are recognised by their tooltip.
fn has_accessible_name(widget: &gtk::Widget) -> bool {
    if let Some(row) = widget.downcast_ref::<adw::SwitchRow>() {
        return !row.title().is_empty();
    }
    widget.tooltip_text().is_some_and(|text| !text.is_empty())
        || text_property(widget, "label").is_some()
        || text_property(widget, "text").is_some()
        || find_descendant::<gtk::Label>(widget, &|label| !label.text().is_empty()).is_some()
}

/// Reports `unnamed <type>` for every checked control at or below `root` that
/// has no accessible name (NFR-01). Nothing is reported for a tree whose
/// controls are all named.
///
/// The walk runs when the main loop is idle, so a control that is still being
/// built is judged when it is complete. Only mapped widgets are checked: one
/// that is hidden (the switcher bar while the window is wide) is not in what
/// the author or an assistive technology reaches.
fn report_unnamed(root: &gtk::Widget) {
    let root = root.clone();
    glib::idle_add_local_full(glib::Priority::LOW, move || {
        // Depth-first over the tree, `root` included: popovers and dialogs
        // parented to a widget are among its children.
        let mut pending = vec![root.clone()];
        while let Some(widget) = pending.pop() {
            let kind = widget.type_().name();
            let checked = widget.is::<adw::SwitchRow>() || NAMED_CONTROLS.contains(&kind);
            let inside_internal = widget
                .parent()
                .is_some_and(|parent| LIBRARY_PARTS.contains(&parent.type_().name()));
            if checked && widget.is_mapped() && !inside_internal && !has_accessible_name(&widget) {
                report(Line::Unnamed(kind));
            }
            let mut child = widget.first_child();
            while let Some(next) = child {
                child = next.next_sibling();
                pending.push(next);
            }
        }
        glib::ControlFlow::Break
    });
}

fn shows_focus(widget: &gtk::Widget) -> bool {
    widget
        .state_flags()
        .contains(gtk::StateFlags::FOCUS_VISIBLE)
}

/// Reports the focused control, and its focus ring when it already shows.
fn report_focus(window: &gtk::Window, state: &Workspace) {
    name_regions(state);
    report_unnamed(window.upcast_ref());
    let Some(focused) = gtk::prelude::GtkWindowExt::focus(window) else {
        return;
    };
    // The focus may sit on an inner widget, such as the text of an entry: walk
    // up to the first control that has one of the reported names.
    let named = std::iter::successors(Some(focused.clone()), |widget| widget.parent())
        .find(|widget| FOCUS_NAMES.contains(&widget.widget_name().as_str()));
    // A MARGIN pane that holds a focusable section hands the focus to it, which
    // a build without a section never does (FR-02).
    let name = named.map(|widget| match widget.widget_name().as_str() {
        "margin-pane" if widget != focused => MARGIN_SECTION_FOCUS.to_owned(),
        // The menu of the text is a child of the text. While it opens the text reports
        // the focus too, and only an entry with the focus takes the next key.
        "editor" | "pages" if focused.type_().name() == "GtkModelButton" => {
            TEXT_MENU_FOCUS.to_owned()
        }
        name => name.to_owned(),
    });
    // A widget outside the list still moved the focus, which the script counts.
    report(Line::Focus(name.as_deref().unwrap_or("other")));
    // A ring still off is reported by the `focus-visible` notification.
    if shows_focus(&focused) {
        report(Line::FocusVisible(true));
    }
}

#[cfg(test)]
mod tests {
    use super::{menu_items, reported_action, run, Line, Status, FOCUS_NAMES};
    use gtk::gio;
    use gtk::prelude::Cast;
    use std::fs;
    use std::io;

    #[test]
    fn every_line_is_one_ascii_kind_and_value() {
        for (line, expected) in [
            (Line::Ready, "ready\n"),
            (Line::Focus("editor"), "focus editor\n"),
            (Line::FocusVisible(true), "focus-visible true\n"),
            (Line::Page("library"), "page library\n"),
            (Line::Books(2), "books 2\n"),
            (Line::Status(Status::Unsaved), "status unsaved\n"),
            (Line::Status(Status::Saved), "status saved\n"),
            (Line::Status(Status::NotSaved), "status not-saved\n"),
            (
                Line::Status(Status::RecoveryRequired),
                "status recovery-required\n",
            ),
            (Line::Status(Status::Recovered), "status recovered\n"),
            (
                Line::Status(Status::RecoveryPostponed),
                "status recovery-postponed\n",
            ),
            (Line::Action("library"), "action library\n"),
            (Line::Action("win.undo"), "action win.undo\n"),
            (
                Line::Menu("win.bold,win.flush!"),
                "menu win.bold,win.flush!\n",
            ),
            (Line::Unnamed("AdwSwitchRow"), "unnamed AdwSwitchRow\n"),
        ] {
            assert!(expected.is_ascii());
            assert_eq!(line.to_string(), expected);
        }
    }

    /// A model of two sections, the way a host builds it; no display needed.
    fn two_section_model() -> gio::Menu {
        let first = gio::Menu::new();
        first.append(Some("Bold"), Some("win.bold"));
        first.append(Some("Strike"), Some("win.strike"));
        let second = gio::Menu::new();
        second.append(Some("Delete"), Some("win.delete-chapter"));
        let root = gio::Menu::new();
        root.append_section(Some("Format"), &first);
        root.append_section(None, &second);
        root
    }

    #[test]
    fn menu_items_lists_sections_in_display_order_and_marks_disabled_actions() {
        let model = two_section_model();

        let items = menu_items(model.upcast_ref(), &|action| action != "win.strike");

        assert_eq!(items, "win.bold,win.strike!,win.delete-chapter");
    }

    #[test]
    fn menu_items_puts_a_submenu_in_brackets() {
        let model = two_section_model();
        let submenu = gio::Menu::new();
        submenu.append(Some("Rename"), Some("win.rename-chapter"));
        model.insert_submenu(1, Some("Chapter"), &submenu);

        let items = menu_items(model.upcast_ref(), &|_| true);

        assert_eq!(
            items,
            "win.bold,win.strike,[,win.rename-chapter,],win.delete-chapter"
        );
    }

    #[test]
    fn menu_items_of_an_empty_model_is_empty() {
        let model = gio::Menu::new();

        assert_eq!(menu_items(model.upcast_ref(), &|_| true), "");
    }

    #[test]
    fn reported_action_names_a_table_action_by_its_full_name() {
        assert_eq!(
            reported_action("rename-chapter"),
            Some("win.rename-chapter")
        );
    }

    #[test]
    fn reported_action_names_the_view_action_the_table_does_not_list() {
        assert_eq!(reported_action("show-view"), Some("win.show-view"));
    }

    #[test]
    fn reported_action_ignores_an_action_no_key_reaches() {
        assert_eq!(reported_action("not-an-action"), None);
    }

    #[test]
    fn every_f6_region_is_a_focus_name() {
        for region in ["corner-status", "book-pane", "margin-pane", "header-bar"] {
            assert!(FOCUS_NAMES.contains(&region), "{region}");
        }
    }

    /// Returns before GTK is touched, so no display is needed.
    #[test]
    fn an_existing_library_directory_is_refused_and_left_untouched() {
        let work = tempfile::tempdir().unwrap();
        let library = work.path().join("library");
        fs::create_dir(&library).unwrap();
        let report = work.path().join("report");

        let error = run(&library, &report).unwrap_err();

        assert_eq!(
            error.downcast_ref::<io::Error>().map(io::Error::kind),
            Some(io::ErrorKind::AlreadyExists)
        );
        assert_eq!(fs::read_dir(&library).unwrap().count(), 0);
        assert!(!report.exists());
    }
}
