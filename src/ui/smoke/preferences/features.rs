//! Smoke scenarios of the Features page of Preferences: one switch row per
//! offered feature, saved through `FeatureState`, reverted with a path-free toast
//! when the save fails, and nothing written by opening the dialog.
//!
//! The page exists only where a module is compiled in, so the scenarios that
//! flip a row run in the `fixture` build; every build checks that a build without
//! modules has no page. A failed assertion panics, so `--smoke` fails.

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;
use stesura_core::storage::Library;

use super::looks;
use crate::ui::feature_state::FeatureState;
use crate::ui::preferences::features_page::{features_page, FeaturesContext};

/// A library file with the fixture feature absent and two unknown ids.
const WITH_UNKNOWN: &str =
    "schema_version = 1\n\n[features]\nzz-other = false\nzz-unknown = true\n";

/// The state of one window over a temporary library, and what the page told it.
#[cfg_attr(
    not(feature = "fixture"),
    allow(
        dead_code,
        reason = "only the fixture scenarios read the root and the toasts"
    )
)]
struct Rig {
    root: tempfile::TempDir,
    window: adw::ApplicationWindow,
    state: Rc<FeatureState>,
    context: FeaturesContext,
    toasts: Rc<RefCell<Vec<String>>>,
}

fn application() -> adw::Application {
    gio::Application::default()
        .and_downcast::<adw::Application>()
        .expect("the smoke application is the default one")
}

fn library_file(root: &Path) -> std::path::PathBuf {
    root.join("library.toml")
}

fn rig(text: &str) -> Rig {
    let root = tempfile::tempdir().expect("a temporary library");
    fs::write(library_file(root.path()), text).expect("the library file");
    let library = Library::open(root.path()).expect("the library opens");
    let app = application();
    let window = adw::ApplicationWindow::new(&app);
    let (state, error) = FeatureState::new(&library, &looks(&library), &window, &app);
    assert!(error.is_none(), "a healthy file: {error:?}");
    let toasts = Rc::new(RefCell::new(Vec::new()));
    let shown = Rc::clone(&toasts);
    let context = FeaturesContext {
        library,
        window: window.clone(),
        app,
        hosts: Rc::new(|| None),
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

/// A build without modules offers no page (FR-17).
#[cfg(not(any(
    feature = "cards",
    feature = "chapter-notes",
    feature = "fixture",
    feature = "footnotes",
    feature = "covers",
    feature = "focus-mode",
    feature = "goals",
    feature = "litrpg",
    feature = "more-exports",
    feature = "page-views",
    feature = "pen-names",
    feature = "poetry",
    feature = "screenplay",
    feature = "vim-keys"
)))]
fn no_module_no_page() {
    let rig = rig(WITH_UNKNOWN);
    assert!(
        features_page(&rig.state, &rig.context).is_none(),
        "no module is compiled in, so there is no Features page"
    );
    rig.window.destroy();
}

pub(super) fn run() {
    #[cfg(not(any(
        feature = "cards",
        feature = "chapter-notes",
        feature = "fixture",
        feature = "footnotes",
        feature = "covers",
        feature = "focus-mode",
        feature = "goals",
        feature = "litrpg",
        feature = "more-exports",
        feature = "page-views",
        feature = "pen-names",
        feature = "poetry",
        feature = "screenplay",
        feature = "vim-keys"
    )))]
    no_module_no_page();
    #[cfg(feature = "fixture")]
    with_module::run();
}

/// The scenarios that need the fixture feature.
#[cfg(feature = "fixture")]
mod with_module {
    use super::*;
    use crate::ui::hosts::Owner;
    use crate::ui::preferences::{Preferences, PreferencesPageItem};
    use stesura_core::features::FeatureRegistry;

    /// Every widget under `root` that is a `T`, in tree order.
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

    fn rows(page: &adw::PreferencesPage) -> Vec<adw::SwitchRow> {
        descendants::<adw::SwitchRow>(page.upcast_ref())
    }

    fn fixture_row(page: &adw::PreferencesPage) -> adw::SwitchRow {
        let descriptors = FeatureRegistry::compiled().descriptors();
        let fixture = descriptors.iter().position(|found| found.id == "fixture");
        rows(page).remove(fixture.expect("this build has the fixture module"))
    }

    /// One group, one row per descriptor, texts from the descriptor, no
    /// "All Features" row and none for an id the build does not know (OQ-09).
    fn page_shape() {
        let rig = rig(WITH_UNKNOWN);
        let page = features_page(&rig.state, &rig.context).expect("a module is compiled in");
        let groups = descendants::<adw::PreferencesGroup>(page.upcast_ref());
        assert_eq!(groups.len(), 1, "one group");
        assert_eq!(groups[0].title(), "Optional Features");
        let descriptors = FeatureRegistry::compiled().descriptors();
        let rows = rows(&page);
        assert_eq!(rows.len(), descriptors.len(), "one row per offered feature");
        for (row, descriptor) in rows.iter().zip(descriptors) {
            assert_eq!(row.title(), descriptor.label);
            assert_eq!(row.subtitle().as_deref(), Some(descriptor.description));
            assert!(!row.title().is_empty(), "the accessible name is the title");
            // This library is from before the switches of the two that it had (OPT-01).
            let was_there = ["chapter-notes", "poetry"].contains(&descriptor.id);
            assert_eq!(row.is_active(), was_there, "{}", descriptor.id);
            assert_ne!(row.title(), "All Features");
            assert!(!row.title().contains("zz-"), "no row for an unknown id");
        }
        assert_eq!(rig.context.handler_runs.get(), 0, "building flips nothing");
        rig.window.destroy();
    }

    /// Flipping on and off saves each time and keeps the unknown keys.
    fn flips_save() {
        let rig = rig(WITH_UNKNOWN);
        let page = features_page(&rig.state, &rig.context).expect("a page");
        let row = fixture_row(&page);

        row.set_active(true);
        let stored = fs::read_to_string(library_file(rig.root.path())).expect("the file");
        assert!(stored.contains("fixture = true"), "{stored}");
        assert!(stored.contains("zz-unknown = true"), "{stored}");
        assert!(stored.contains("zz-other = false"), "{stored}");
        assert!(rig.state.enabled("fixture"));

        row.set_active(false);
        let stored = fs::read_to_string(library_file(rig.root.path())).expect("the file");
        assert!(stored.contains("fixture = false"), "{stored}");
        assert!(stored.contains("zz-unknown = true"), "{stored}");
        assert!(!rig.state.enabled("fixture"));
        assert_eq!(rig.context.handler_runs.get(), 2, "one run per flip");
        assert!(rig.toasts.borrow().is_empty(), "no toast on success");
        rig.window.destroy();
    }

    /// A refused save returns the switch to its stored position after exactly
    /// one handler run, queues a path-free toast and keeps the outside bytes.
    fn failed_save_reverts() {
        let rig = rig(WITH_UNKNOWN);
        let page = features_page(&rig.state, &rig.context).expect("a page");
        let row = fixture_row(&page);
        let external = format!("{WITH_UNKNOWN}# edited elsewhere\n");
        fs::write(library_file(rig.root.path()), &external).expect("an outside edit");

        row.set_active(true);

        assert!(
            !row.is_active(),
            "the switch returns to its stored position"
        );
        assert!(
            !rig.state.enabled("fixture"),
            "the stored state is unchanged"
        );
        assert_eq!(
            rig.context.handler_runs.get(),
            1,
            "the revert did not re-enter"
        );
        let toasts = rig.toasts.borrow();
        assert_eq!(toasts.len(), 1, "one toast");
        assert!(!toasts[0].is_empty(), "the toast says something");
        let root = rig.root.path().to_string_lossy().into_owned();
        assert!(
            !toasts[0].contains(&root),
            "the toast names no path: {}",
            toasts[0]
        );
        assert_eq!(
            fs::read_to_string(library_file(rig.root.path())).expect("the file"),
            external,
            "the outside bytes are kept"
        );
        rig.window.destroy();
    }

    /// Presenting the dialog reads the stored state and writes nothing (NFR-06).
    fn opening_writes_nothing() {
        let rig = rig(WITH_UNKNOWN);
        let path = library_file(rig.root.path());
        let before = (
            fs::read(&path).expect("bytes"),
            fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .expect("mtime"),
        );
        let mut preferences = Preferences::new();
        let (state, context) = (Rc::clone(&rig.state), rig.context.clone());
        preferences
            .add_page(PreferencesPageItem::new(
                "features",
                Owner::Shell,
                move || features_page(&state, &context).expect("a page"),
            ))
            .expect("the page registers");

        preferences.present(&rig.window, None);

        let after = (
            fs::read(&path).expect("bytes"),
            fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .expect("mtime"),
        );
        assert_eq!(after, before, "opening the dialog wrote nothing");
        assert_eq!(rig.context.handler_runs.get(), 0, "no handler ran");
        rig.window.destroy();
    }

    pub(super) fn run() {
        page_shape();
        flips_save();
        failed_save_reverts();
        opening_writes_nothing();
    }
}
