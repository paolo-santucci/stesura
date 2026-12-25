//! Alignment smoke scenario: the manuscript text wears the page tokens
//! (`page.ink`, `type.body.default`, `type.body.size`, bible 4.1 and 4.3).
//!
//! GTK draws the text of a `GtkTextView` with the style of the view's own CSS
//! node, not with the style of its `text` child node. A rule on the child
//! parses and matches but changes no glyph, so the scenario reads what the
//! view itself resolved, in the light and the dark scheme and at two zooms.
//! Nothing is printed.

use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gio, glib, pango};
use stesura_core::storage::Library;

use crate::ui::chapter_heads::HEAD_SCALE;
use crate::ui::manuscript_view::ManuscriptView;
use crate::ui::page_theme::BODY_SIZE_PX;
use crate::ui::window::build_window;

/// Runs the scenario.
pub(super) fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.paolosantucci.Stesura.SmokePageText")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the page text smoke application registers");
    let root = tempfile::tempdir().expect("a temporary library");
    let library = Library::open(root.path()).expect("the library opens");
    let book = library
        .create("Il faro", "it-IT")
        .expect("a book")
        .manifest
        .book
        .id;
    let (window, state) = build_window(&app, library);
    state.open_book(book);
    let editor = state.current.borrow().clone().expect("the book opened");
    let view = editor.view().clone();
    // The book is open and not laid out yet: a head given the empty column of
    // that moment would show for one frame, one letter to a line, off the page.
    let head = first_heading(view.upcast_ref()).expect("the chapter has a head");
    assert_ne!(
        head.width_request(),
        0,
        "no head is placed before the view has a column"
    );

    let manager = adw::StyleManager::default();
    let scheme = manager.color_scheme();
    for forced in [adw::ColorScheme::ForceLight, adw::ColorScheme::ForceDark] {
        manager.set_color_scheme(forced);
        run_loop_for(Duration::from_millis(300));
        assert_eq!(
            text_colour(&view),
            view.theme().ink.css(),
            "{forced:?}: the text is drawn in page.ink"
        );
    }
    manager.set_color_scheme(scheme);

    for zoom in [1.0, 1.5] {
        view.set_zoom(zoom);
        run_loop_for(Duration::from_millis(100));
        let font = font_of(&view);
        let family = font.family().expect("the text has a font family");
        assert!(
            family.starts_with("Gelasio"),
            "the text is set in the body font, not in {family}"
        );
        let body = BODY_SIZE_PX * zoom * system_text_scale();
        assert_close(size_px(&font), body, "the body size follows the zoom");
        assert_close(
            head_size_px(&view),
            HEAD_SCALE * body,
            "a chapter head is 1.6 em and is zoomed once",
        );
    }

    drop((head, view, editor));
    crate::ui::smoke::return_to_library(&state);
    window.close();
}

/// The colour the view draws its text with, written like a page token.
fn text_colour(view: &ManuscriptView) -> String {
    let colour = view.color();
    let channel = |value: f32| (value * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(colour.red()),
        channel(colour.green()),
        channel(colour.blue())
    )
}

fn font_of(widget: &impl IsA<gtk::Widget>) -> pango::FontDescription {
    widget
        .pango_context()
        .font_description()
        .expect("a styled widget has a font")
}

/// The size of a font GTK resolved from CSS, which is always in pixels.
fn size_px(font: &pango::FontDescription) -> f64 {
    assert!(font.is_size_absolute(), "GTK resolves CSS sizes to pixels");
    f64::from(font.size()) / f64::from(pango::SCALE)
}

/// The size a chapter head is drawn at: its inherited font times the scale
/// attribute of its label.
fn head_size_px(view: &ManuscriptView) -> f64 {
    let head = first_heading(view.upcast_ref()).expect("the chapter has a head");
    let scale = head
        .attributes()
        .expect("a head has attributes")
        .iterator()
        .get(pango::AttrType::Scale)
        .expect("a head has a scale attribute")
        .downcast_ref::<pango::AttrFloat>()
        .expect("a scale is a float")
        .value();
    size_px(&font_of(&head)) * scale
}

/// Depth-first search for the first label with the heading role.
fn first_heading(root: &gtk::Widget) -> Option<gtk::Label> {
    let mut child = root.first_child();
    while let Some(widget) = child {
        let label = widget.downcast_ref::<gtk::Label>();
        if let Some(head) =
            label.filter(|label| label.accessible_role() == gtk::AccessibleRole::Heading)
        {
            return Some(head.clone());
        }
        if let Some(found) = first_heading(&widget) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// The system text scale: the font resolution against the 96 dpi of CSS.
fn system_text_scale() -> f64 {
    let settings = gtk::Settings::default().expect("a display has settings");
    f64::from(settings.gtk_xft_dpi()) / 1024.0 / 96.0
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 0.05,
        "{what}: {actual} px, expected {expected} px"
    );
}

/// Runs the main loop for `period` of real time.
fn run_loop_for(period: Duration) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while started.elapsed() < period {
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}
