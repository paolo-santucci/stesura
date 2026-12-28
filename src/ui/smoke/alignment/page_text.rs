//! Alignment smoke scenario: the manuscript text wears the page tokens
//! (`page.ink` and the `type.body` tokens, bible 4.1 and 4.3).
//!
//! GTK draws the text of a `GtkTextView` with the style of the view's own CSS
//! node, not with the style of its `text` child node. A rule on the child
//! parses and matches but changes no glyph, so the scenario reads what the
//! view itself resolved, in the light and the dark scheme and at two zooms. The
//! line pitch and the justification are read from the laid out glyphs, because
//! a resolved style does not prove that the text layout uses it. Nothing is
//! printed.

use std::time::{Duration, Instant};

use adw::prelude::*;
use gtk::{gio, glib, pango};
use stesura_core::storage::Library;

use crate::ui::chapter_heads::HEAD_SCALE;
use crate::ui::format_tags::INDENT;
use crate::ui::manuscript_view::ManuscriptView;
use crate::ui::page_theme::{PageTheme, BODY_LINE_HEIGHT};
use crate::ui::smoke::scenario_window;

/// A paragraph and a verse line, each long enough to wrap at every zoom checked.
const LONG_LINE: &str = "The ferry left at nine, though nobody on the quay believed it would, \
    and the lamp turned over the water while the ledger stayed closed on the desk, because \
    counting the crates a second time was easier than deciding whether to be on board.";

/// Runs the scenario.
pub(super) fn run() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokePageText")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the page text smoke application registers");
    let root = tempfile::tempdir().expect("a temporary library");
    let library = Library::open(root.path()).expect("the library opens");
    let mut opened = library.create("Il faro", "it-IT").expect("a book");
    // The first chapter has no title; the second gives a head at the title size.
    library
        .append_chapter(&mut opened, Some("Due"), "")
        .expect("a titled chapter");
    let book = opened.manifest.book.id;
    // The library appends plain text, so the verse is written as Markdown.
    let file = root
        .path()
        .join("books")
        .join(book.to_string())
        .join("manuscript")
        .join(format!("{}.md", opened.manifest.chapters[1].id));
    std::fs::write(file, format!("{LONG_LINE}\n\n| {LONG_LINE}\n"))
        .expect("the second chapter is written");
    let (window, state) = scenario_window(&app, library);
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
        let body = PageTheme::current().body_px * zoom * system_text_scale();
        assert_close(size_px(&font), body, "the body size follows the zoom");
        assert_close(
            head_size_px(&view),
            HEAD_SCALE * body,
            "a chapter head is 1.6 em and is zoomed once",
        );
        // Line 0 is the empty first chapter; the paragraph and the verse follow.
        for line in [1, 2] {
            check_line_pitch(&view, line, BODY_LINE_HEIGHT * body);
        }
        let indent = view
            .buffer()
            .tag_table()
            .lookup(INDENT)
            .expect("the indent tag")
            .indent();
        assert_close(
            f64::from(indent),
            2.0 * PageTheme::current().body_px * zoom,
            "the first-line indent is 2 em of the zoomed body",
        );
        assert!(
            free_space_at_line_end(&view, 1).abs() <= 2,
            "a wrapped line of prose reaches the right edge of the column"
        );
        assert!(
            free_space_at_line_end(&view, 2) > 2,
            "a wrapped line of verse keeps its natural width"
        );
    }

    drop((head, view, editor));
    crate::ui::smoke::return_to_library(&state);
    window.close();
}

/// Checks that the display lines of buffer line `line` are `expected` pixels
/// apart. GTK answers in whole pixels, so the pitch is averaged over the
/// paragraph, which leaves one pixel of rounding for all of its lines.
fn check_line_pitch(view: &ManuscriptView, line: i32, expected: f64) {
    let start = view.buffer().iter_at_line(line).expect("the line exists");
    let mut at = start;
    let mut steps = 0;
    // Walk down the wrapped lines of this paragraph, to its last one.
    loop {
        let mut next = at;
        if !view.forward_display_line(&mut next) || next.line() != line {
            break;
        }
        at = next;
        steps += 1;
    }
    assert!(steps > 0, "buffer line {line} wraps");
    let height = f64::from(view.iter_location(&at).y() - view.iter_location(&start).y());
    assert!(
        (height - expected * f64::from(steps)).abs() <= 1.0,
        "buffer line {line}: {steps} line steps take {height} px, expected {expected} px each"
    );
}

/// The pixels between the last word of the first display line of buffer line
/// `line` and the right edge of its text column.
fn free_space_at_line_end(view: &ManuscriptView, line: i32) -> i32 {
    let mut end = view.buffer().iter_at_line(line).expect("the line exists");
    let margin = end
        .tags()
        .iter()
        .filter(|tag| tag.is_right_margin_set())
        .map(gtk::TextTag::right_margin)
        .next_back()
        .unwrap_or_else(|| view.right_margin());
    assert!(view.forward_display_line(&mut end), "the line wraps");
    // The display line ends with the space the text wrapped at: step back over
    // it to the last letter.
    end.backward_chars(2);
    let last = view.iter_location(&end);
    view.width() - margin - (last.x() + last.width())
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
    let head = heading_where(view.upcast_ref(), &|text| text.contains('\n'))
        .expect("the titled chapter has a head of two lines");
    let attributes = head.attributes().expect("a head has attributes");
    let mut styles = attributes.iterator();
    let mut scale = None;
    // Walk the runs of the head to its end: the title is the last one that is
    // scaled, after the small number.
    loop {
        if let Some(found) = styles.get(pango::AttrType::Scale) {
            let found = found
                .downcast_ref::<pango::AttrFloat>()
                .expect("a scale is a float");
            scale = Some(found.value());
        }
        if !styles.next_style_change() {
            break;
        }
    }
    size_px(&font_of(&head)) * scale.expect("a head has a scale attribute")
}

/// Depth-first search for the first label with the heading role.
fn first_heading(root: &gtk::Widget) -> Option<gtk::Label> {
    heading_where(root, &|_| true)
}

/// The first heading whose text `wanted` accepts.
fn heading_where(root: &gtk::Widget, wanted: &dyn Fn(&str) -> bool) -> Option<gtk::Label> {
    let mut child = root.first_child();
    while let Some(widget) = child {
        let label = widget.downcast_ref::<gtk::Label>();
        if let Some(head) = label.filter(|label| {
            label.accessible_role() == gtk::AccessibleRole::Heading && wanted(&label.label())
        }) {
            return Some(head.clone());
        }
        if let Some(found) = heading_where(&widget, wanted) {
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
