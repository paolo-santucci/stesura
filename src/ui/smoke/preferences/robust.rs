//! Smoke scenarios of Preferences under failure and under rapid use, on the
//! final wiring: a save that is refused by an outside change or an unwritable
//! directory, a second handle that writes first, unknown ids that survive many
//! toggles, twenty rapid flips with GLib criticals fatal, a dialog that writes
//! nothing, and a module switched off while its view and its menu entry are
//! shown (FR-06, FR-19, FR-20, FR-21, NFR-05, NFR-06; EC-08, EC-09, EC-12,
//! EC-13, EC-15).
//!
//! The scenarios need a registered feature, so they run in the `fixture` build
//! only; a build without modules has no Features page to stress and
//! `run` does nothing there. Nothing is printed to stdout, so the golden
//! output does not change; the one scenario that cannot run as root reports
//! "skipped" on stderr. A failed check panics, so `--smoke` fails.

/// Runs the scenarios of this module.
pub(super) fn run() {
    #[cfg(feature = "fixture")]
    scenarios::run();
}

#[cfg(feature = "fixture")]
mod scenarios {
    use std::cell::{Cell, RefCell};
    use std::fs;
    use std::io;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::time::{Duration, Instant, SystemTime};

    use adw::prelude::*;
    use gtk::{gio, glib};
    use stesura_core::features::FeatureRegistry;
    use stesura_core::storage::Library;
    use stesura_core::Error;

    use crate::ui::book_editor::BookEditor;
    use crate::ui::error_text;
    use crate::ui::hosts::BookHosts;
    use crate::ui::preferences::features_page::{features_page, FeaturesContext};
    use crate::ui::smoke::launch;
    use crate::ui::smoke::scenario_window;
    use crate::ui::window::Workspace;

    /// A library file with the fixture feature absent and two unknown ids.
    const WITH_UNKNOWN: &str =
        "schema_version = 1\n\n[features]\nzz-other = false\nzz-unknown = true\n";
    /// What another writer leaves behind: a changed value and an extra key.
    const EXTERNAL: &str =
        "schema_version = 1\n\n[features]\nzz-extra = true\nzz-other = true\nzz-unknown = true\n";
    /// A library file with the fixture feature on.
    const FIXTURE_ON: &str = "schema_version = 1\n\n[features]\nfixture = true\n";
    /// The window actions the fixture feature registers.
    const ACTIONS: [&str; 2] = ["fixture-first", "fixture-second"];
    /// How long a step waits for the interface to answer.
    const WAIT: Duration = Duration::from_secs(10);
    /// Toggles of the alternating run that must keep the unknown ids.
    const ALTERNATING_FLIPS: usize = 100;
    /// Flips of the rapid run.
    const RAPID_FLIPS: usize = 20;
    /// Paragraphs of the book the view scenario scrolls.
    const PARAGRAPHS: usize = 80;
    /// The scroll offset the view scenario sets, in pixels.
    const SCROLL_TO: f64 = 150.0;

    /// A window over a temporary library, a Features page context wired to it,
    /// and what that page told.
    struct Rig {
        root: tempfile::TempDir,
        window: adw::ApplicationWindow,
        state: Rc<Workspace>,
        context: FeaturesContext,
        toasts: Rc<RefCell<Vec<String>>>,
    }

    /// Where the caret and the selection stand in a buffer, as offsets.
    #[derive(Debug, PartialEq)]
    struct Place {
        caret: i32,
        selection: Option<(i32, i32)>,
    }

    /// Runs the main loop for `duration`: mapping, layout and dialogs need frames.
    fn run_loop_for(duration: Duration) {
        let context = glib::MainContext::default();
        let started = Instant::now();
        while started.elapsed() < duration {
            context.iteration(false);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Runs the main loop until `done` holds.
    ///
    /// # Panics
    /// When `done` still fails after [`WAIT`].
    fn wait_until(what: &str, done: impl Fn() -> bool) {
        let context = glib::MainContext::default();
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < WAIT, "timed out waiting for {what}");
            context.iteration(false);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Every widget below `root` that is a `T`, in tree order.
    fn descendants<T: IsA<gtk::Widget>>(root: &gtk::Widget) -> Vec<T> {
        let mut found = Vec::new();
        let mut child = root.first_child();
        while let Some(widget) = child {
            if let Some(typed) = widget.downcast_ref::<T>() {
                found.push(typed.clone());
            }
            found.extend(descendants::<T>(&widget));
            child = widget.next_sibling();
        }
        found
    }

    /// The texts of the labels below `root`.
    fn label_texts(root: &gtk::Widget) -> Vec<String> {
        descendants::<gtk::Label>(root)
            .iter()
            .map(|label| label.label().to_string())
            .collect()
    }

    fn library_file(root: &Path) -> PathBuf {
        root.join("library.toml")
    }

    /// A window over a library whose `library.toml` holds `file`, with a
    /// Features page context that reads the hosts of the open book.
    fn rig(app: &adw::Application, file: &str) -> Rig {
        let root = tempfile::tempdir().expect("a temporary library");
        fs::write(library_file(root.path()), file).expect("the library file");
        let library = Library::open(root.path()).expect("the library opens");
        let (window, state) = scenario_window(app, library);
        window.set_default_size(1000, 600);
        let toasts = Rc::new(RefCell::new(Vec::new()));
        let shown = Rc::clone(&toasts);
        let workspace = Rc::downgrade(&state);
        let context = FeaturesContext {
            library: state.library.clone(),
            window: window.clone(),
            app: app.clone(),
            hosts: Rc::new(move || {
                let state = workspace.upgrade()?;
                let editor = state.current.borrow().clone()?;
                let hosts: BookHosts = editor.page().hosts.clone();
                Some(hosts)
            }),
            show_toast: Rc::new(move |toast| {
                shown.borrow_mut().push(
                    toast
                        .title()
                        .map(|title| title.to_string())
                        .unwrap_or_default(),
                );
            }),
            changed: Rc::new(|| ()),
            handler_runs: Rc::new(Cell::new(0)),
        };
        Rig {
            root,
            window,
            state,
            context,
            toasts,
        }
    }

    /// Creates a book of `paragraphs` paragraphs and opens it, as a click on
    /// its shelf row does; returns its hosts.
    fn open_book(state: &Rc<Workspace>, paragraphs: usize) -> BookHosts {
        let mut opened = state.library.create("Il ponte", "it-IT").expect("a book");
        let first = opened.manifest.chapters[0].id;
        let prose = vec!["Elisa arrivò sul ponte."; paragraphs].join("\n\n");
        state
            .library
            .save_chapter(&mut opened, first, &prose)
            .expect("the chapter text");
        state.refresh_library();
        state.open_book(opened.manifest.book.id);
        run_loop_for(Duration::from_millis(250));
        let editor = state.current.borrow().clone().expect("the book opened");
        let hosts = editor.page().hosts.clone();
        hosts
    }

    /// The switch of the fixture module below `root`.
    fn fixture_row(root: &gtk::Widget) -> adw::SwitchRow {
        let mut descriptors = FeatureRegistry::compiled().descriptors().iter();
        let fixture = descriptors.find(|found| found.id == "fixture");
        let label = fixture.expect("this build has the fixture module").label;
        // Other pages of Preferences have switches of their own.
        let mut rows = descendants::<adw::SwitchRow>(root).into_iter();
        rows.find(|row| row.title() == crate::ui::preferences::features_page::translated(label))
            .expect("the switch of the fixture module")
    }

    /// The switch of the fixture module on a freshly built Features page.
    fn first_row(rig: &Rig) -> adw::SwitchRow {
        let page = features_page(&rig.state.features, &rig.context).expect("a page");
        fixture_row(page.upcast_ref())
    }

    /// How many actions of `window` carry `name`.
    fn occurrences(window: &adw::ApplicationWindow, name: &str) -> usize {
        window
            .list_actions()
            .iter()
            .filter(|listed| listed.as_str() == name)
            .count()
    }

    /// Whether every fixture action is on the window exactly once.
    fn each_action_once(window: &adw::ApplicationWindow) -> bool {
        ACTIONS.iter().all(|name| occurrences(window, name) == 1)
    }

    /// Whether no fixture action is on the window.
    fn no_action(window: &adw::ApplicationWindow) -> bool {
        ACTIONS.iter().all(|name| occurrences(window, name) == 0)
    }

    /// The toasts queued so far.
    fn toasts(rig: &Rig) -> Vec<String> {
        rig.toasts.borrow().clone()
    }

    /// Checks the shared outcome of a refused save: the switch is back at the
    /// stored position after one handler run, one path-free toast holds the
    /// wording of `error`, and no action was registered.
    fn assert_refused(rig: &Rig, row: &adw::SwitchRow, error: &Error) {
        let wording = error_text::message(error);
        let root = rig.root.path().to_string_lossy().into_owned();
        assert!(
            !row.is_active(),
            "the switch returns to its stored position"
        );
        assert!(
            !rig.state.features.enabled("fixture"),
            "the stored state is unchanged"
        );
        assert_eq!(
            rig.context.handler_runs.get(),
            1,
            "the revert did not re-enter"
        );
        assert_eq!(
            toasts(rig),
            std::slice::from_ref(&wording),
            "one toast with the error wording"
        );
        assert!(
            !wording.contains(&root),
            "the toast names no path: {wording}"
        );
        assert!(no_action(&rig.window), "no action was registered");
    }

    /// The library file changed outside Stesura after it was read: the flip is
    /// refused, the outside bytes stay, and once the page is rebuilt the next
    /// flip succeeds on the refreshed state (EC-08).
    fn external_change_is_refused_and_the_next_flip_succeeds(app: &adw::Application) {
        let rig = rig(app, WITH_UNKNOWN);
        let hosts = open_book(&rig.state, 1);
        let before = hosts.describe();
        let row = first_row(&rig);
        let path = library_file(rig.root.path());
        fs::write(&path, EXTERNAL).expect("an outside edit");

        row.set_active(true);

        assert_refused(&rig, &row, &Error::ExternalChange);
        assert_eq!(hosts.describe(), before, "the hosts are unchanged");
        assert_eq!(
            fs::read_to_string(&path).expect("the file"),
            EXTERNAL,
            "the outside bytes are kept"
        );

        let rebuilt = first_row(&rig);
        rebuilt.set_active(true);

        let stored = fs::read_to_string(&path).expect("the file");
        assert!(
            stored.contains("fixture = true"),
            "the second flip is saved: {stored}"
        );
        assert!(
            stored.contains("zz-extra = true"),
            "the outside key is kept: {stored}"
        );
        assert!(
            rig.state.features.enabled("fixture"),
            "the state follows the second flip"
        );
        assert!(
            each_action_once(&rig.window),
            "the actions follow the second flip"
        );
        assert_eq!(toasts(&rig).len(), 1, "the second flip raised no toast");
        drop(hosts);
        finish(rig);
    }

    /// A second handle on the library writes first, as another process would:
    /// the refused toggle brings the switch and the actions to the disk state
    /// and never overwrites it (EC-12).
    fn a_second_handle_writing_first_refreshes_to_the_disk_state(app: &adw::Application) {
        let rig = rig(app, WITH_UNKNOWN);
        open_book(&rig.state, 1);
        let row = first_row(&rig);
        let other = Library::open(rig.root.path()).expect("a second handle");
        let mut theirs = other.library_state().expect("their state");
        theirs
            .features_mut()
            .set(&FeatureRegistry::compiled(), "fixture", true)
            .expect("the fixture feature is registered");
        other
            .save_library_state(&mut theirs)
            .expect("the other process writes first");
        let written = fs::read(library_file(rig.root.path())).expect("their bytes");

        row.set_active(true);

        assert_eq!(
            rig.context.handler_runs.get(),
            1,
            "the refusal ran the handler once"
        );
        assert_eq!(toasts(&rig), [error_text::message(&Error::ExternalChange)]);
        assert_eq!(
            fs::read(library_file(rig.root.path())).expect("the file"),
            written,
            "their bytes are kept"
        );
        assert!(
            rig.state.features.enabled("fixture"),
            "the state is refreshed to the disk"
        );
        assert!(row.is_active(), "the switch shows the disk state");
        assert!(
            each_action_once(&rig.window),
            "the actions show the disk state"
        );
        finish(rig);
    }

    /// Whether the effective user can create a file in `dir`; true means the
    /// mode of the directory does not bind this user (root).
    fn mode_does_not_bind(dir: &Path) -> bool {
        let probe = dir.join(".probe");
        let writable = fs::write(&probe, b"").is_ok();
        if writable {
            fs::remove_file(&probe).expect("the probe goes");
        }
        writable
    }

    /// The library directory is read-only: the flip is refused with the error
    /// of the failed write, and the file is untouched (EC-08). Reported as
    /// skipped when the effective user is not bound by the mode.
    fn an_unwritable_library_is_refused(app: &adw::Application) {
        let rig = rig(app, WITH_UNKNOWN);
        let hosts = open_book(&rig.state, 1);
        let before = hosts.describe();
        let row = first_row(&rig);
        let dir = rig.root.path();
        let mode = fs::metadata(dir)
            .expect("the directory")
            .permissions()
            .mode();
        fs::set_permissions(dir, fs::Permissions::from_mode(0o555)).expect("read-only");
        if mode_does_not_bind(dir) {
            fs::set_permissions(dir, fs::Permissions::from_mode(mode)).expect("writable again");
            eprintln!("SKIPPED: the read-only library scenario, the effective user is not bound by mode 0555 (root)");
            drop(hosts);
            finish(rig);
            return;
        }

        row.set_active(true);

        fs::set_permissions(dir, fs::Permissions::from_mode(mode)).expect("writable again");
        assert_refused(&rig, &row, &Error::Io(io::Error::other("write refused")));
        assert_eq!(hosts.describe(), before, "the hosts are unchanged");
        assert_eq!(
            fs::read_to_string(library_file(dir)).expect("the file"),
            WITH_UNKNOWN,
            "the file is untouched"
        );
        drop(hosts);
        finish(rig);
    }

    /// A hundred alternating toggles keep the unknown ids and their values.
    fn alternating_toggles_keep_the_unknown_ids(app: &adw::Application) {
        let rig = rig(app, WITH_UNKNOWN);
        let row = first_row(&rig);
        for step in 0..ALTERNATING_FLIPS {
            row.set_active(step % 2 == 0);
            let stored = fs::read_to_string(library_file(rig.root.path())).expect("the file");
            assert!(
                stored.contains("zz-unknown = true"),
                "step {step}: {stored}"
            );
            assert!(stored.contains("zz-other = false"), "step {step}: {stored}");
        }
        let stored = fs::read_to_string(library_file(rig.root.path())).expect("the file");
        assert!(
            stored.contains("fixture = false"),
            "the last flip is off: {stored}"
        );
        assert_eq!(rig.context.handler_runs.get(), 100, "one run per flip");
        assert!(toasts(&rig).is_empty(), "no toast on success");
        finish(rig);
    }

    /// Twenty rapid flips with GLib criticals fatal: each action is registered
    /// once at the end, and the saved state equals the last position (EC-15).
    fn rapid_flips_register_each_action_once(app: &adw::Application) {
        let rig = rig(app, FIXTURE_ON);
        let row = first_row(&rig);
        assert!(row.is_active(), "the fixture feature starts on");
        let previous = glib::log_set_always_fatal(
            glib::LogLevels::LEVEL_ERROR | glib::LogLevels::LEVEL_CRITICAL,
        );
        for step in 0..RAPID_FLIPS {
            row.set_active(step % 2 == 1);
        }
        glib::log_set_always_fatal(previous);
        assert!(row.is_active(), "the last flip is on");
        assert!(
            each_action_once(&rig.window),
            "each action is registered once"
        );
        assert!(
            rig.state.features.enabled("fixture"),
            "the state equals the last position"
        );
        let stored = fs::read_to_string(library_file(rig.root.path())).expect("the file");
        assert!(
            stored.contains("fixture = true"),
            "the file equals the last position: {stored}"
        );
        assert_eq!(rig.context.handler_runs.get(), 20, "one run per flip");
        assert!(toasts(&rig).is_empty(), "no toast on success");
        finish(rig);
    }

    /// What a directory holds, by name, with the modification time of the library file.
    fn snapshot(root: &Path) -> (Vec<String>, Vec<u8>, SystemTime) {
        let mut names: Vec<String> = fs::read_dir(root)
            .expect("the directory")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        let file = library_file(root);
        let modified = fs::metadata(&file)
            .and_then(|meta| meta.modified())
            .expect("mtime");
        (names, fs::read(&file).expect("bytes"), modified)
    }

    /// Opening the dialog and closing it again writes nothing: same bytes, same
    /// modification time, no new file (NFR-06).
    fn opening_and_closing_writes_nothing(app: &adw::Application) {
        let rig = rig(app, WITH_UNKNOWN);
        let before = snapshot(rig.root.path());

        act(&rig.window, "preferences");
        let dialog = visible_preferences(&rig.window);
        dialog.close();
        wait_until("the dialog to close", || {
            rig.window.visible_dialog().is_none()
        });

        assert_eq!(
            snapshot(rig.root.path()),
            before,
            "bytes, time and files are the same"
        );
        finish(rig);
    }

    /// Activates a window action and lets the loop run.
    fn act(window: &adw::ApplicationWindow, name: &str) {
        window
            .lookup_action(name)
            .unwrap_or_else(|| panic!("the window has no action {name}"))
            .activate(None);
        run_loop_for(Duration::from_millis(300));
    }

    /// The dialog of `window` as a Preferences dialog.
    fn visible_preferences(window: &adw::ApplicationWindow) -> adw::PreferencesDialog {
        window
            .visible_dialog()
            .and_downcast::<adw::PreferencesDialog>()
            .expect("the Preferences dialog is the visible one")
    }

    /// The place of the caret and the selection in `buffer`.
    fn place(buffer: &gtk::TextBuffer) -> Place {
        Place {
            caret: buffer.cursor_position(),
            selection: buffer
                .selection_bounds()
                .map(|(start, end)| (start.offset(), end.offset())),
        }
    }

    /// The main-menu button of the book window.
    fn main_menu_button(window: &adw::ApplicationWindow) -> gtk::MenuButton {
        launch::find_named(window.upcast_ref(), "main-menu")
            .and_downcast::<gtk::MenuButton>()
            .expect("the main menu button")
    }

    /// A book window with the fixture module on, a 5-character selection and a
    /// scroll offset in Manuscript, and the fixture view shown.
    struct ShownView {
        rig: Rig,
        hosts: BookHosts,
        editor: Rc<BookEditor>,
        scroll: gtk::Adjustment,
        kept_place: Place,
        kept_scroll: f64,
    }

    /// Opens a long book, selects five characters, scrolls and shows the fixture view.
    fn show_fixture_view(app: &adw::Application) -> ShownView {
        let rig = rig(app, FIXTURE_ON);
        let hosts = open_book(&rig.state, PARAGRAPHS);
        let editor = rig.state.current.borrow().clone().expect("the book");
        let buffer = editor.view().buffer();
        let scroll = editor.surface().scroll();
        assert!(
            scroll.upper() - scroll.page_size() > SCROLL_TO,
            "the book is long enough to scroll"
        );
        editor.view().grab_focus();
        // Focus changes settle first: GTK clears a selection when the text view
        // gains or loses the focus, so the selection is made after they did.
        run_loop_for(Duration::from_millis(300));
        buffer.select_range(&buffer.iter_at_offset(3), &buffer.iter_at_offset(8));
        scroll.set_value(SCROLL_TO);
        run_loop_for(Duration::from_millis(100));
        let (kept_place, kept_scroll) = (place(&buffer), scroll.value());
        assert_eq!(
            kept_place.selection,
            Some((3, 8)),
            "a 5-character selection"
        );
        assert!(kept_scroll > 0.0, "the page scrolled");
        hosts.views.stack().set_visible_child_name("fixture-view");
        ShownView {
            rig,
            hosts,
            editor,
            scroll,
            kept_place,
            kept_scroll,
        }
    }

    /// Flips the switch of the fixture module off in the Preferences dialog and
    /// returns the dialog, still open.
    fn switch_module_off_in_the_dialog(window: &adw::ApplicationWindow) -> adw::PreferencesDialog {
        act(window, "preferences");
        let dialog = visible_preferences(window);
        fixture_row(dialog.upcast_ref()).set_active(false);
        run_loop_for(Duration::from_millis(300));
        dialog
    }

    /// Manuscript is shown again with caret, selection and scroll as they were.
    fn assert_back_in_the_manuscript(shown: &ShownView) {
        let buffer = shown.editor.view().buffer();
        assert_eq!(
            shown.hosts.views.stack().visible_child_name().as_deref(),
            Some("manuscript")
        );
        assert_eq!(
            place(&buffer),
            shown.kept_place,
            "the caret and the selection are kept"
        );
        assert!(
            (shown.scroll.value() - shown.kept_scroll).abs() < 0.5,
            "the scroll is kept"
        );
        assert!(
            no_action(&shown.rig.window),
            "the actions went with the module"
        );
    }

    /// The module is switched off from the Preferences dialog while its view is
    /// shown: Manuscript is shown again with caret, selection and scroll
    /// unchanged, and once the modal dialog closes the text view holds the focus
    /// (EC-13, FR-06).
    fn module_off_while_its_view_is_shown(app: &adw::Application) {
        let shown = show_fixture_view(app);

        let dialog = switch_module_off_in_the_dialog(&shown.rig.window);

        assert_back_in_the_manuscript(&shown);
        dialog.close();
        wait_until("the dialog to close", || {
            shown.rig.window.visible_dialog().is_none()
        });
        wait_until("the text view to hold the focus", || {
            gtk::prelude::GtkWindowExt::focus(&shown.rig.window)
                == Some(shown.editor.view().clone().upcast::<gtk::Widget>())
        });
        let ShownView {
            rig, hosts, editor, ..
        } = shown;
        drop((hosts, editor));
        finish(rig);
    }

    /// The module is switched off while the main-menu popover is open on its
    /// entry: the entry leaves the open popover, which stays open (EC-13).
    /// The popover holds the focus while it is open, so the focus is not
    /// asserted here.
    fn module_off_while_its_menu_entry_is_open(app: &adw::Application) {
        let shown = show_fixture_view(app);
        let menu = main_menu_button(&shown.rig.window);
        menu.popup();
        run_loop_for(Duration::from_millis(300));
        let popover = menu.popover().expect("the main menu popover");
        assert!(popover.is_visible(), "the popover is open");
        assert!(label_texts(popover.upcast_ref()).contains(&"fixture-output".to_owned()));

        let dialog = switch_module_off_in_the_dialog(&shown.rig.window);

        assert_back_in_the_manuscript(&shown);
        assert!(popover.is_visible(), "the popover stays open");
        assert!(!label_texts(popover.upcast_ref()).contains(&"fixture-output".to_owned()));
        dialog.close();
        wait_until("the dialog to close", || {
            shown.rig.window.visible_dialog().is_none()
        });
        popover.popdown();
        let ShownView {
            rig, hosts, editor, ..
        } = shown;
        drop((hosts, editor));
        finish(rig);
    }

    /// Closes the book of `rig` and its window.
    fn finish(rig: Rig) {
        crate::ui::smoke::return_to_library(&rig.state);
        rig.window.close();
    }

    pub(super) fn run() {
        let app = adw::Application::builder()
            .application_id("io.github.paolo_santucci.Stesura.SmokePreferencesRobust")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        app.register(None::<&gio::Cancellable>)
            .expect("the preferences robustness smoke application registers");
        external_change_is_refused_and_the_next_flip_succeeds(&app);
        a_second_handle_writing_first_refreshes_to_the_disk_state(&app);
        an_unwritable_library_is_refused(&app);
        alternating_toggles_keep_the_unknown_ids(&app);
        rapid_flips_register_each_action_once(&app);
        opening_and_closing_writes_nothing(&app);
        module_off_while_its_view_is_shown(&app);
        module_off_while_its_menu_entry_is_open(&app);
    }
}
