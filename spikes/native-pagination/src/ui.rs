use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use adw::prelude::*;
use gtk::{gdk, gio, glib, pango};
use stesura_pagination_spike::pagination::{paginate, paragraphs, Paragraph, Plan};

const MARGIN: i32 = 44;
const V_MARGIN: i32 = 32;
const PAGE_BODY: i32 = 680;
const GUTTER: i32 = 24;
const PAR_SPACING: i32 = 8;
const FONT_PX: f64 = 18.0;

pub fn run(text: String) {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.PaginationSpike")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| build_window(app, &text));
    app.run_with_args(&["stesura-pagination-spike"]);
}

fn manuscript_view(text: &str) -> gtk::TextView {
    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_text(text);
    buffer.set_enable_undo(true);
    let view = gtk::TextView::builder()
        .buffer(&buffer)
        .wrap_mode(gtk::WrapMode::WordChar)
        .left_margin(MARGIN)
        .right_margin(MARGIN)
        .top_margin(V_MARGIN)
        .bottom_margin(V_MARGIN)
        .pixels_below_lines(PAR_SPACING)
        .accepts_tab(false)
        .build();
    view.add_css_class("manuscript");
    view
}

fn install_style() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data("textview.manuscript { font-family: serif; font-size: 18px; }");
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn build_window(app: &adw::Application, text: &str) {
    install_style();
    let view = manuscript_view(text);
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&view)
        .build();
    let drawing = gtk::DrawingArea::builder()
        .can_target(false)
        .focusable(false)
        .build();
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&scroll));
    overlay.add_overlay(&drawing);

    let clamp = adw::Clamp::builder()
        .maximum_size(680)
        .tightening_threshold(680)
        .child(&overlay)
        .vexpand(true)
        .build();
    let status = gtk::Label::new(None);
    status.add_css_class("dim-label");
    status.set_margin_top(6);
    status.set_margin_bottom(6);

    let header = adw::HeaderBar::new();
    let title = adw::WindowTitle::new("Stesura", "Native pagination experiment");
    header.set_title_widget(Some(&title));
    let toggle = gtk::ToggleButton::with_label("Pages");
    toggle.set_active(true);
    header.pack_start(&toggle);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&header);
    root.append(&clamp);
    root.append(&status);
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .default_width(1050)
        .default_height(800)
        .title("Stesura pagination spike")
        .build();
    window.set_content(Some(&root));

    let state = Rc::new(Experiment::new(view.clone(), drawing.clone(), status));
    let handle = Rc::downgrade(&state);
    toggle.connect_toggled(move |button| {
        if let Some(handle) = handle.upgrade() {
            handle.paged.set(button.is_active());
            handle.schedule();
        }
    });
    let handle = Rc::downgrade(&state);
    view.buffer().connect_changed(move |_| {
        if let Some(handle) = handle.upgrade() {
            handle.schedule();
        }
    });
    let handle = Rc::downgrade(&state);
    view.add_tick_callback(move |widget, _| {
        if let Some(handle) = handle.upgrade() {
            let width = widget.width();
            if width > 2 * MARGIN && handle.width.replace(width) != width {
                handle.schedule();
            }
            glib::ControlFlow::Continue
        } else {
            glib::ControlFlow::Break
        }
    });
    let area = drawing.downgrade();
    scroll.vadjustment().connect_value_changed(move |_| {
        if let Some(area) = area.upgrade() {
            area.queue_draw();
        }
    });
    let handle = Rc::downgrade(&state);
    drawing.set_draw_func(move |_, cr, width, height| {
        if let Some(handle) = handle.upgrade() {
            handle.draw_gutters(cr, width, height);
        }
    });

    let action = gio::SimpleAction::new("toggle-pages", None);
    action.connect_activate(move |_, _| toggle.set_active(!toggle.is_active()));
    window.add_action(&action);
    app.set_accels_for_action("win.toggle-pages", &["<Ctrl><Shift>p"]);
    let owner = state.clone();
    window.connect_destroy(move |_| {
        if let Some(source) = owner.pending.borrow_mut().take() {
            source.remove();
        }
    });
    window.present();
    view.grab_focus();
    state.schedule();
}

struct Experiment {
    view: gtk::TextView,
    drawing: gtk::DrawingArea,
    status: gtk::Label,
    paged: Cell<bool>,
    width: Cell<i32>,
    cache_width: Cell<i32>,
    cache: RefCell<HashMap<String, i32>>,
    tags: RefCell<Vec<gtk::TextTag>>,
    plan: RefCell<Plan>,
    pending: RefCell<Option<glib::SourceId>>,
}

impl Experiment {
    fn new(view: gtk::TextView, drawing: gtk::DrawingArea, status: gtk::Label) -> Self {
        Self {
            view,
            drawing,
            status,
            paged: Cell::new(true),
            width: Cell::new(0),
            cache_width: Cell::new(0),
            cache: RefCell::new(HashMap::new()),
            tags: RefCell::new(Vec::new()),
            plan: RefCell::new(Plan::default()),
            pending: RefCell::new(None),
        }
    }

    fn schedule(self: &Rc<Self>) {
        if let Some(source) = self.pending.borrow_mut().take() {
            source.remove();
        }
        let state = Rc::downgrade(self);
        let source = glib::timeout_add_local_once(Duration::from_millis(120), move || {
            if let Some(state) = state.upgrade() {
                state.pending.borrow_mut().take();
                state.reflow();
            }
        });
        *self.pending.borrow_mut() = Some(source);
    }

    fn reflow(&self) {
        let width = self.view.width() - 2 * MARGIN;
        if width <= 0 {
            return;
        }
        let start = Instant::now();
        let buffer = self.view.buffer();
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
        let words = text.split_whitespace().count();
        let mut tags = self.tags.borrow_mut();
        clear_tags(&buffer, &mut tags);
        if !self.paged.get() {
            *self.plan.borrow_mut() = Plan::default();
            self.status.set_text(&format!("{words} words · Continuous"));
            self.drawing.queue_draw();
            return;
        }

        if self.cache_width.replace(width) != width {
            self.cache.borrow_mut().clear();
        }
        let (measured, misses) = measure(&self.view, &text, width, &mut self.cache.borrow_mut());
        let plan = paginate(&measured, PAGE_BODY, 2 * V_MARGIN + GUTTER);
        apply_tags(&buffer, &plan, &mut tags);
        self.status.set_text(&format!(
            "{words} words · {} estimated pages · {} oversized · {misses} measured · {:.1} ms",
            plan.pages,
            plan.oversized,
            start.elapsed().as_secs_f64() * 1000.0
        ));
        *self.plan.borrow_mut() = plan;
        self.drawing.queue_draw();
    }

    fn draw_gutters(&self, cr: &gtk::cairo::Context, width: i32, height: i32) {
        if !self.paged.get() {
            return;
        }
        let visible = self.view.visible_rect();
        let buffer = self.view.buffer();
        let Some(color) = self.view.style_context().lookup_color("window_bg_color") else {
            return;
        };
        cr.set_source_rgba(
            f64::from(color.red()),
            f64::from(color.green()),
            f64::from(color.blue()),
            1.0,
        );
        let (first, _) = self.view.line_at_y(visible.y().saturating_sub(100));
        let (last, _) = self.view.line_at_y(visible.y() + height + 100);
        for page_break in &self.plan.borrow().breaks {
            if page_break.start < first.offset() || page_break.start > last.offset() {
                continue;
            }
            if page_break.start >= buffer.char_count() {
                continue;
            }
            let iter = buffer.iter_at_offset(page_break.start);
            let y = self.view.iter_location(&iter).y() - visible.y() - V_MARGIN - GUTTER;
            cr.rectangle(0.0, f64::from(y), f64::from(width), f64::from(GUTTER));
            let _ = cr.fill();
        }
    }
}

fn measure(
    view: &gtk::TextView,
    text: &str,
    width: i32,
    cache: &mut HashMap<String, i32>,
) -> (Vec<Paragraph>, usize) {
    let layout = view.create_pango_layout(None);
    let mut font = pango::FontDescription::from_string("Serif");
    font.set_absolute_size(FONT_PX * f64::from(pango::SCALE));
    layout.set_font_description(Some(&font));
    layout.set_width(width * pango::SCALE);
    layout.set_wrap(pango::WrapMode::WordChar);
    let mut next_cache = HashMap::new();
    let mut misses = 0;
    let mut measured = Vec::new();
    for (start, end, paragraph) in paragraphs(text) {
        let height = if let Some(&height) = next_cache.get(paragraph).or_else(|| cache.get(paragraph)) {
            height
        } else {
            misses += 1;
            layout.set_text(if paragraph.is_empty() { " " } else { paragraph });
            layout.pixel_size().1 + PAR_SPACING
        };
        if !next_cache.contains_key(paragraph) {
            next_cache.insert(paragraph.to_owned(), height);
        }
        measured.push(Paragraph { start, end, height });
    }
    *cache = next_cache;
    (measured, misses)
}

fn clear_tags(buffer: &gtk::TextBuffer, tags: &mut Vec<gtk::TextTag>) {
    for tag in tags.drain(..) {
        buffer.tag_table().remove(&tag);
    }
}

fn apply_tags(buffer: &gtk::TextBuffer, plan: &Plan, tags: &mut Vec<gtk::TextTag>) {
    let mut by_padding = HashMap::new();
    for page_break in &plan.breaks {
        let tag = by_padding.entry(page_break.padding).or_insert_with(|| {
            let tag = gtk::TextTag::builder()
                .pixels_above_lines(page_break.padding)
                .build();
            buffer.tag_table().add(&tag);
            tags.push(tag.clone());
            tag
        });
        buffer.apply_tag(
            tag,
            &buffer.iter_at_offset(page_break.start),
            &buffer.iter_at_offset(page_break.end),
        );
    }
}

pub fn smoke() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    adw::init()?;
    install_style();
    let original = "È l'alba.\n\nIl ponte è lontano.\n\nUna storia.\n";
    let view = manuscript_view(original);
    let buffer = view.buffer();
    let mut cache = HashMap::new();
    let mut tags = Vec::new();
    let (measured, _) = measure(&view, original, 180, &mut cache);
    let plan = paginate(&measured, 65, 50);
    assert!(!plan.breaks.is_empty());

    buffer.select_range(&buffer.iter_at_offset(25), &buffer.iter_at_offset(2));
    let selection = buffer.selection_bounds().map(|(a, b)| (a.offset(), b.offset()));
    let cursor = buffer.cursor_position();
    apply_tags(&buffer, &plan, &mut tags);
    assert_eq!(
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), true),
        original
    );
    assert_eq!(buffer.cursor_position(), cursor);
    assert_eq!(
        buffer.selection_bounds().map(|(a, b)| (a.offset(), b.offset())),
        selection
    );
    clear_tags(&buffer, &mut tags);

    buffer.place_cursor(&buffer.end_iter());
    buffer.begin_user_action();
    buffer.insert_at_cursor("È 🌱");
    buffer.end_user_action();
    let edited = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
    let (measured, misses) = measure(&view, &edited, 180, &mut cache);
    assert!(misses <= 1);
    apply_tags(&buffer, &paginate(&measured, 65, 50), &mut tags);
    buffer.undo();
    assert_eq!(
        buffer.text(&buffer.start_iter(), &buffer.end_iter(), true),
        original
    );
    buffer.redo();
    assert_eq!(buffer.text(&buffer.start_iter(), &buffer.end_iter(), true), edited);
    println!("GTK buffer smoke: selection, content, reflow cache, undo/redo");
    Ok(())
}

/// Exercise the actual Rust/Pango measurement path with a long manuscript.
/// These measurements exclude GTK tag application, widget reflow and frame latency.
pub fn benchmark() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    adw::init()?;
    let original = stesura_pagination_spike::sample::manuscript(true);
    let view = manuscript_view("");
    let mut cache = HashMap::new();
    let width = 592;

    let start = Instant::now();
    let (cold, cold_misses) = measure(&view, &original, width, &mut cache);
    let cold_plan = paginate(&cold, PAGE_BODY, 2 * V_MARGIN + GUTTER);
    let cold_ms = start.elapsed().as_secs_f64() * 1000.0;

    let start = Instant::now();
    let (warm, warm_misses) = measure(&view, &original, width, &mut cache);
    let warm_plan = paginate(&warm, PAGE_BODY, 2 * V_MARGIN + GUTTER);
    let warm_ms = start.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(cold, warm);
    assert_eq!(cold_plan, warm_plan);
    assert_eq!(warm_misses, 0);

    let mut edited = original.clone();
    let mut middle = edited.len() / 2;
    while !edited.is_char_boundary(middle) {
        middle += 1;
    }
    let offset = middle + edited[middle..]
        .find('\n')
        .unwrap_or(edited.len() - middle);
    edited.insert_str(offset, &" È una prova. 🌱".repeat(40));

    let start = Instant::now();
    let (changed, edit_misses) = measure(&view, &edited, width, &mut cache);
    let changed_plan = paginate(&changed, PAGE_BODY, 2 * V_MARGIN + GUTTER);
    let edit_ms = start.elapsed().as_secs_f64() * 1000.0;
    let (full, _) = measure(&view, &edited, width, &mut HashMap::new());
    assert_eq!(changed, full);
    assert_eq!(
        changed_plan,
        paginate(&full, PAGE_BODY, 2 * V_MARGIN + GUTTER)
    );
    assert_eq!(edit_misses, 1);
    println!(
        "{} words; {} initial measurements, {:.2} ms cold, {:.2} ms warm, {:.2} ms edited; {} edited measurement; {} -> {} estimated pages",
        original.split_whitespace().count(),
        cold_misses,
        cold_ms,
        warm_ms,
        edit_ms,
        edit_misses,
        cold_plan.pages,
        changed_plan.pages
    );
    Ok(())
}
