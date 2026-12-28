//! Smoke scenario of `FeatureState`: the registry state is saved before anything
//! changes, the feature actions follow it, and a module that fails to install
//! leaves the hosts as they were.
//!
//! The toggling scenarios need a registered feature, which only the `fixture`
//! build has. The damaged-file scenario runs in every build. A failed assertion
//! panics, so `--smoke` fails.

use std::fs;
use std::path::Path;

use adw::prelude::*;
use gtk::gio;
use stesura_core::storage::Library;
use stesura_core::Error;

use super::looks;
use crate::ui::feature_state::FeatureState;

/// A `library.toml` that no build accepts.
const DAMAGED: &str = "schema_version = [not toml\n";

/// The file of `root`.
fn library_file(root: &Path) -> std::path::PathBuf {
    root.join("library.toml")
}

fn application() -> adw::Application {
    gio::Application::default()
        .and_downcast::<adw::Application>()
        .expect("the smoke application is the default one")
}

/// A damaged `library.toml` gives the default state and the error, and the
/// bytes on disk stay as they were (FR-19, NFR-06).
fn damaged_file() {
    let root = tempfile::tempdir().expect("a temporary library");
    fs::write(library_file(root.path()), DAMAGED).expect("the damaged file");
    let library = Library::open(root.path()).expect("the library opens");
    let app = application();
    let window = adw::ApplicationWindow::new(&app);

    let (state, error) = FeatureState::new(&library, &looks(&library), &window, &app);

    assert!(
        matches!(error, Some(Error::InvalidRegistry)),
        "a damaged file is reported: {error:?}"
    );
    assert!(
        !state.enabled("fixture"),
        "the default state enables nothing"
    );
    assert_eq!(
        fs::read_to_string(library_file(root.path())).expect("the file stays"),
        DAMAGED,
        "nothing is written over a damaged file"
    );
    window.destroy();
}

/// Runs the scenarios of this module.
pub(super) fn run() {
    damaged_file();
    #[cfg(feature = "fixture")]
    toggling::run();
}

/// The scenarios that need the fixture feature.
#[cfg(feature = "fixture")]
mod toggling {
    use super::*;
    use crate::ui::feature_modules::ModuleUi;
    use crate::ui::feature_state::ToggleContext;
    use crate::ui::hosts::aid_host::AidHost;
    use crate::ui::hosts::margin_host::{MarginHost, MarginSection};
    use crate::ui::hosts::menu_host::MenuHost;
    use crate::ui::hosts::offer_host::OfferHost;
    use crate::ui::hosts::page_host::PageHost;
    use crate::ui::hosts::slots::{MAIN_MENU, ROW_MENU};
    use crate::ui::hosts::status_host::StatusHost;
    use crate::ui::hosts::view_host::{ViewHost, ViewItem};
    use crate::ui::hosts::{BookHosts, HostError, HostItem, Owner};
    use crate::ui::manuscript_view::ManuscriptView;
    use crate::ui::page_area::PageArea;

    /// A library file with the fixture feature absent and two unknown ids.
    const WITH_UNKNOWN: &str =
        "schema_version = 1\n\n[features]\nzz-other = false\nzz-unknown = true\n";
    const FIXTURE_ACTIONS: [&str; 2] = ["fixture-first", "fixture-second"];
    const OWNER: Owner = Owner::Feature("fixture");
    /// The book title the window title shows (author content, not interface text).
    const BOOK_TITLE: &str = "Il ponte";

    fn hosts() -> BookHosts {
        let header = adw::HeaderBar::new();
        let toolbar = adw::ToolbarView::new();
        let title = adw::WindowTitle::new(BOOK_TITLE, "");
        BookHosts {
            views: ViewHost::new(&header, &toolbar, &title),
            pages: PageHost::new(&PageArea::new(&ManuscriptView::new())),
            margin: MarginHost::new(&gtk::Box::new(gtk::Orientation::Vertical, 0)),
            main_menu: MenuHost::new(MAIN_MENU),
            row_menu: MenuHost::new(ROW_MENU),
            faces: OfferHost::new(),
            sections: OfferHost::new(),
            footnotes: OfferHost::new(),
            formats: OfferHost::new(),
            export_pages: OfferHost::new(),
            looks: OfferHost::new(),
            note_pages: OfferHost::new(),
            aids: AidHost::default(),
            status: StatusHost::default(),
        }
    }

    fn margin(id: &'static str) -> HostItem {
        HostItem::Margin(MarginSection {
            id,
            owner: OWNER,
            order: 100,
            heading: || "Heading".to_owned(),
            widget: gtk::Box::new(gtk::Orientation::Vertical, 0).upcast(),
        })
    }

    fn view(id: &'static str) -> HostItem {
        HostItem::View(ViewItem {
            id,
            owner: OWNER,
            order: 100,
            title: || "View".to_owned(),
            icon: "view-list-symbolic",
            widget: gtk::Button::new().upcast(),
            focus: None,
            follows_caret: false,
        })
    }

    /// Registers a MARGIN section, a view, and the same view id again.
    fn install_faulty(hosts: &BookHosts) -> Result<(), HostError> {
        hosts.register("margin", margin("state-smoke-first"))?;
        hosts.register("view", view("state-smoke-view"))?;
        hosts.register("view", view("state-smoke-view"))
    }

    fn install_well_formed(hosts: &BookHosts) -> Result<(), HostError> {
        hosts.register("margin", margin("state-smoke-second"))
    }

    const FAULTY_THEN_GOOD: &[ModuleUi] = &[
        ModuleUi {
            feature_id: "fixture",
            install: install_faulty,
        },
        ModuleUi {
            feature_id: "fixture",
            install: install_well_formed,
        },
    ];

    /// How many actions of `window` carry `name`.
    fn occurrences(window: &adw::ApplicationWindow, name: &str) -> usize {
        window
            .list_actions()
            .iter()
            .filter(|listed| listed.as_str() == name)
            .count()
    }

    fn assert_actions(window: &adw::ApplicationWindow, count: usize, why: &str) {
        for name in FIXTURE_ACTIONS {
            assert_eq!(occurrences(window, name), count, "{name}: {why}");
        }
    }

    fn library_with(root: &Path, text: &str) -> Library {
        fs::write(library_file(root), text).expect("the library file");
        Library::open(root).expect("the library opens")
    }

    /// Saving keeps unknown ids, and the actions follow the saved flag.
    fn saves_first_and_follows() {
        let root = tempfile::tempdir().expect("a temporary library");
        let library = library_with(root.path(), WITH_UNKNOWN);
        let app = application();
        let window = adw::ApplicationWindow::new(&app);
        let (state, error) = FeatureState::new(&library, &looks(&library), &window, &app);
        assert!(error.is_none(), "a healthy file: {error:?}");
        assert_actions(&window, 0, "disabled at the start");
        let context = ToggleContext {
            library: &library,
            window: &window,
            app: &app,
            hosts: None,
        };

        state
            .set("fixture", true, &context)
            .expect("enabling saves");
        let stored = fs::read_to_string(library_file(root.path())).expect("the file");
        assert!(stored.contains("fixture = true"), "{stored}");
        assert!(stored.contains("zz-unknown = true"), "{stored}");
        assert!(stored.contains("zz-other = false"), "{stored}");
        assert!(state.enabled("fixture"));
        assert_actions(&window, 1, "registered once after enabling");
        state
            .set("fixture", true, &context)
            .expect("enabling twice");
        assert_actions(&window, 1, "still registered once");

        state
            .set("fixture", false, &context)
            .expect("disabling saves");
        assert!(!state.enabled("fixture"));
        assert_actions(&window, 0, "removed after disabling");
        let stored = fs::read_to_string(library_file(root.path())).expect("the file");
        assert!(stored.contains("zz-unknown = true"), "{stored}");
        assert!(stored.contains("zz-other = false"), "{stored}");
        window.destroy();
    }

    /// A refused toggle changes no state, no action and no byte.
    fn refused_toggles_change_nothing() {
        let root = tempfile::tempdir().expect("a temporary library");
        let library = library_with(root.path(), WITH_UNKNOWN);
        let app = application();
        let window = adw::ApplicationWindow::new(&app);
        let (state, _) = FeatureState::new(&library, &looks(&library), &window, &app);
        let context = ToggleContext {
            library: &library,
            window: &window,
            app: &app,
            hosts: None,
        };

        let external = format!("{WITH_UNKNOWN}# edited elsewhere\n");
        fs::write(library_file(root.path()), &external).expect("an outside edit");
        let result = state.set("fixture", true, &context);
        assert!(
            matches!(result, Err(Error::ExternalChange)),
            "an outside change is refused: {result:?}"
        );
        assert!(!state.enabled("fixture"), "the stored state is unchanged");
        assert_actions(&window, 0, "no action after a refused toggle");
        assert_eq!(
            fs::read_to_string(library_file(root.path())).expect("the file"),
            external,
            "the outside bytes are kept"
        );

        let result = state.set("nope", true, &context);
        assert!(
            matches!(result, Err(Error::UnknownFeature)),
            "an unknown id is refused: {result:?}"
        );
        assert_eq!(
            fs::read_to_string(library_file(root.path())).expect("the file"),
            external,
            "an unknown id writes nothing"
        );
        window.destroy();
    }

    /// A module whose second registration fails leaves the hosts as they were,
    /// and the next module still installs.
    fn faulty_module_is_skipped() {
        let root = tempfile::tempdir().expect("a temporary library");
        let library = library_with(
            root.path(),
            "schema_version = 1\n\n[features]\nfixture = true\n",
        );
        let app = application();
        let window = adw::ApplicationWindow::new(&app);
        let (state, error) = FeatureState::new_with_modules(
            &library,
            &looks(&library),
            &window,
            &app,
            FAULTY_THEN_GOOD,
        );
        assert!(error.is_none(), "a healthy file: {error:?}");
        let hosts = hosts();
        let before = hosts.describe();

        let result = state.contribute(&hosts);

        assert!(
            matches!(result, Err(HostError::DuplicateId("state-smoke-view"))),
            "the first fault is returned: {result:?}"
        );
        let after = hosts.describe();
        assert_eq!(after.views, before.views, "the faulty module left no view");
        assert_eq!(
            after.margin,
            ["state-smoke-second"],
            "only the well-formed module installed"
        );

        let context = ToggleContext {
            library: &library,
            window: &window,
            app: &app,
            hosts: Some(&hosts),
        };
        state
            .set("fixture", false, &context)
            .expect("disabling saves");
        assert_eq!(
            hosts.describe(),
            before,
            "disabling removes the module's items"
        );
        window.destroy();
    }

    pub(super) fn run() {
        saves_first_and_follows();
        refused_toggles_change_nothing();
        faulty_module_is_skipped();
    }
}
