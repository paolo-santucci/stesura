//! Second candidate: native GTK drawing surface with Pango visual lines and a
//! single GtkTextBuffer shared with the continuous GtkTextView.
//! This is an exploratory plain-text editor, not a production text widget.

use adw::prelude::*;
use gtk::{gdk, gio, glib, pango};
use std::{cell::{Cell, RefCell}, collections::HashMap, fs::File, io::Write, path::Path, rc::Rc, time::Instant};
use stesura_pagination_spike::{incremental::Plan, line_pages::{facing_position, Line}};

const PAGE_W: i32 = 400;
const PAGE_H: i32 = 520;
const MARGIN: i32 = 36;
const GAP: i32 = 16;
const BODY: i32 = PAGE_H - 2 * MARGIN;
const SPREAD_W: i32 = 2 * PAGE_W + 3 * GAP;

struct ShapedParagraph {
    measured: Vec<Line>,
    lines: Vec<pango::LayoutLine>,
    x: Vec<f64>,
    // LayoutLine depends on the originating layout; never mutate it.
    _layout: pango::Layout,
}

impl ShapedParagraph {
    fn new(area: &gtk::DrawingArea, part: &str) -> Self {
        let layout = area.create_pango_layout(None);
        let mut font = pango::FontDescription::from_string("Serif");
        font.set_absolute_size(18.0 * f64::from(pango::SCALE));
        layout.set_font_description(Some(&font));
        layout.set_width((PAGE_W - 2 * MARGIN) * pango::SCALE);
        layout.set_wrap(pango::WrapMode::WordChar);
        let mut measured = crate::line_probe::shape(&layout, part.strip_suffix('\n').unwrap_or(part));
        measured.last_mut().expect("empty paragraph has a line").source.end = part.len();
        let lines = layout.lines_readonly();
        let mut iter = layout.iter();
        let mut x = Vec::with_capacity(lines.len());
        loop {
            let (_, logical) = iter.line_extents();
            x.push(units(logical.x()));
            if !iter.next_line() { break; }
        }
        assert_eq!(lines.len(), x.len());
        Self { measured, lines, x, _layout: layout }
    }
}

struct VisualLine {
    paragraph: Rc<ShapedParagraph>,
    index: usize,
    base: usize,
}

impl VisualLine {
    fn line(&self) -> &pango::LayoutLine {
        &self.paragraph.lines[self.index]
    }
    fn x(&self) -> f64 {
        self.paragraph.x[self.index]
    }
}

struct Snapshot {
    text: String,
    plan: Plan,
    lines: Vec<VisualLine>,
    char_offsets: Vec<usize>,
    cache: HashMap<String, Rc<ShapedParagraph>>,
    context_serial: u32,
    misses: usize,
}

impl Snapshot {
    fn new(area: &gtk::DrawingArea, text: String, previous: Option<&Self>) -> Self {
        let context_serial = area.pango_context().serial();
        let previous = previous.filter(|p| p.context_serial == context_serial);
        let mut cache = HashMap::new();
        let mut measured = Vec::new();
        let mut lines = Vec::new();
        let mut base = 0;
        let mut misses = 0;
        for part in text.split_inclusive('\n').chain((text.is_empty() || text.ends_with('\n')).then_some("")) {
            let shaped = cache.entry(part.to_owned()).or_insert_with(|| {
                if let Some(old) = previous.and_then(|p| p.cache.get(part)) {
                    old.clone()
                } else {
                    misses += 1;
                    Rc::new(ShapedParagraph::new(area, part))
                }
            });
            for (index, line) in shaped.measured.iter().enumerate() {
                measured.push(Line {
                    source: (base + line.source.start)..(base + line.source.end),
                    height: line.height,
                });
                lines.push(VisualLine { paragraph: shaped.clone(), index, base });
            }
            base += part.len();
        }
        let plan = match previous {
            Some(old) => old.plan.reflow(&measured, text.len(), BODY),
            None => Plan::full(&measured, text.len(), BODY),
        }.expect("fixture lines fit page body");
        let char_offsets = text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
        Self { text, plan, lines, char_offsets, cache, context_serial, misses }
    }

    fn pages(&self) -> usize {
        self.plan.placements.last().map_or(1, |p| p.page + 1)
    }

    fn byte_at_char(&self, offset: i32) -> usize {
        self.char_offsets.get(offset.max(0) as usize).copied().unwrap_or(self.text.len())
    }

    fn char_at_byte(&self, byte: usize) -> i32 {
        self.char_offsets.binary_search(&byte).expect("Pango offset at UTF-8 character boundary") as i32
    }

    fn line_at_byte(&self, byte: usize) -> usize {
        self.plan.placements.partition_point(|p| p.source.start <= byte)
            .saturating_sub(1)
    }

    fn line_end(&self, i: usize) -> usize {
        let visual = &self.lines[i];
        let line = visual.line();
        visual.base + (line.start_index() + line.length()) as usize
    }

    fn caret_x(&self, i: usize, byte: usize) -> f64 {
        let visual = &self.lines[i];
        let index = byte.clamp(self.plan.placements[i].source.start, self.line_end(i)) - visual.base;
        visual.x() + units(visual.line().index_to_x(index as i32, false))
    }

    fn hit_line(&self, i: usize, x: f64) -> i32 {
        let visual = &self.lines[i];
        let relative = ((x - visual.x()) * f64::from(pango::SCALE)).round() as i32;
        let hit = visual.line().x_to_index(relative);
        let byte = (visual.base + hit.index().max(0) as usize).min(self.line_end(i));
        let offset = self.char_at_byte(byte) + hit.trailing();
        offset.min(self.char_at_byte(self.line_end(i)))
    }

    fn line_range(&self, first: usize, end: usize) -> std::ops::Range<usize> {
        self.plan.placements.partition_point(|p| p.page < first)..
            self.plan.placements.partition_point(|p| p.page < end)
    }

    fn hit(&self, x: f64, y: f64) -> Option<i32> {
        if x < f64::from(GAP) || y < f64::from(GAP) { return None; }
        let row = ((y - f64::from(GAP)) / f64::from(PAGE_H + GAP)).floor() as usize;
        let col = ((x - f64::from(GAP)) / f64::from(PAGE_W + GAP)).floor() as usize;
        if col > 1 || (row == 0 && col == 0) { return None; }
        let page = if row == 0 { 0 } else { row * 2 - 1 + col };
        if page >= self.pages() { return None; }
        let (px, py) = origin(page);
        if x >= px + f64::from(PAGE_W) { return None; }
        self.line_range(page, page + 1).find_map(|i| {
            let p = &self.plan.placements[i];
            let line_y = py + f64::from(MARGIN + p.y);
            (y >= line_y && y < line_y + f64::from(p.height))
                .then(|| self.hit_line(i, x - px - f64::from(MARGIN)))
        })
    }

    fn caret_rect(&self, offset: i32) -> gdk::Rectangle {
        let byte = self.byte_at_char(offset);
        let i = self.line_at_byte(byte);
        let p = &self.plan.placements[i];
        let (px, py) = origin(p.page);
        gdk::Rectangle::new(
            (px + f64::from(MARGIN) + self.caret_x(i, byte)).round() as i32,
            (py + f64::from(MARGIN + p.y)).round() as i32,
            1,
            p.height,
        )
    }
}

fn units(value: i32) -> f64 {
    f64::from(value) / f64::from(pango::SCALE)
}

fn origin(page: usize) -> (f64, f64) {
    let (row, column) = facing_position(page);
    (
        f64::from(GAP + column as i32 * (PAGE_W + GAP)),
        f64::from(GAP + row as i32 * (PAGE_H + GAP)),
    )
}

fn content(buffer: &gtk::TextBuffer) -> String {
    buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).to_string()
}

fn color(area: &gtk::DrawingArea, cr: &gtk::cairo::Context, name: &str, fallback: (f64, f64, f64)) {
    if let Some(c) = area.style_context().lookup_color(name) {
        cr.set_source_rgba(f64::from(c.red()), f64::from(c.green()), f64::from(c.blue()), f64::from(c.alpha()));
    } else {
        cr.set_source_rgb(fallback.0, fallback.1, fallback.2);
    }
}

struct Surface {
    buffer: gtk::TextBuffer,
    area: gtk::DrawingArea,
    viewport: gtk::Grid,
    vadj: gtk::Adjustment,
    hadj: gtk::Adjustment,
    drawn_lines: Cell<usize>,
    draw_count: Cell<usize>,
    im: gtk::IMMulticontext,
    snapshot: RefCell<Snapshot>,
}

impl Surface {
    fn new(buffer: gtk::TextBuffer) -> Rc<Self> {
        let area = gtk::DrawingArea::builder()
            .focusable(true)
            .hexpand(true).vexpand(true)
            .build();
        let vadj = gtk::Adjustment::new(0.0, 0.0, 0.0, 40.0, 400.0, 0.0);
        let hadj = gtk::Adjustment::new(0.0, 0.0, 0.0, 40.0, 400.0, 0.0);
        let viewport = gtk::Grid::new();
        viewport.attach(&area, 0, 0, 1, 1);
        viewport.attach(&gtk::Scrollbar::new(gtk::Orientation::Vertical, Some(&vadj)), 1, 0, 1, 1);
        viewport.attach(&gtk::Scrollbar::new(gtk::Orientation::Horizontal, Some(&hadj)), 0, 1, 1, 1);
        let im = gtk::IMMulticontext::new();
        im.set_client_widget(Some(&area));
        // Commit-only spike: full preedit/surrounding text remains a gate.
        im.set_use_preedit(false);
        let snapshot = Snapshot::new(&area, content(&buffer), None);
        let state = Rc::new(Self { buffer, area, viewport, vadj, hadj, im, snapshot: RefCell::new(snapshot), drawn_lines: Cell::new(0), draw_count: Cell::new(0) });
        state.bind();
        state.configure_viewport();
        state
    }

    fn bind(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.area.set_draw_func(move |_, cr, _, _| {
            if let Some(state) = weak.upgrade() {
                state.draw(cr);
            }
        });
        let weak = Rc::downgrade(self);
        self.area.connect_resize(move |_, _, _| {
            if let Some(state) = weak.upgrade() {
                state.configure_viewport();
                state.reveal_caret();
            }
        });
        for adjustment in [&self.vadj, &self.hadj] {
            let weak = Rc::downgrade(self);
            adjustment.connect_value_changed(move |_| {
                if let Some(state) = weak.upgrade() {
                    state.update_im_location();
                    state.area.queue_draw();
                }
            });
        }
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        let weak = Rc::downgrade(self);
        scroll.connect_scroll(move |_, dx, dy| {
            if let Some(state) = weak.upgrade() {
                state.hadj.set_value(state.hadj.value() + dx * 40.0);
                state.vadj.set_value(state.vadj.value() + dy * 40.0);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        self.area.add_controller(scroll);
        let weak = Rc::downgrade(self);
        self.buffer.connect_changed(move |_| {
            if let Some(state) = weak.upgrade() {
                state.refresh();
            }
        });
        let weak = Rc::downgrade(self);
        self.buffer.connect_mark_set(move |_, _, _| {
            if let Some(state) = weak.upgrade() {
                state.area.queue_draw();
            }
        });
        let weak = Rc::downgrade(self);
        self.im.connect_commit(move |_, text| {
            if let Some(state) = weak.upgrade() {
                state.replace_selection(text);
            }
        });

        let focus = gtk::EventControllerFocus::new();
        let weak = Rc::downgrade(self);
        focus.connect_enter(move |_| {
            if let Some(state) = weak.upgrade() {
                state.im.focus_in();
                state.reveal_caret();
            }
        });
        let weak = Rc::downgrade(self);
        focus.connect_leave(move |_| {
            if let Some(state) = weak.upgrade() {
                state.im.focus_out();
                state.area.queue_draw();
            }
        });
        self.area.add_controller(focus);

        let click = gtk::GestureClick::new();
        click.set_button(1);
        let weak = Rc::downgrade(self);
        click.connect_pressed(move |_, _, x, y| {
            if let Some(state) = weak.upgrade() {
                let offset = state.snapshot.borrow().hit(x + state.hadj.value(), y + state.vadj.value());
                if let Some(offset) = offset {
                    state.area.grab_focus();
                    state.buffer.place_cursor(&state.buffer.iter_at_offset(offset));
                    state.reveal_caret();
                }
            }
        });
        self.area.add_controller(click);

        let keys = gtk::EventControllerKey::new();
        keys.set_im_context(Some(&self.im));
        let weak = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, mods| {
            if let Some(state) = weak.upgrade() {
                if state.key(key, mods) {
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
        self.area.add_controller(keys);
    }

    fn refresh(&self) {
        let next = Snapshot::new(&self.area, content(&self.buffer), Some(&self.snapshot.borrow()));
        *self.snapshot.borrow_mut() = next;
        self.configure_viewport();
        self.reveal_caret();
    }

    fn configure_viewport(&self) {
        let (row, _) = facing_position(self.snapshot.borrow().pages() - 1);
        let total_height = GAP + (row as i32 + 1) * (PAGE_H + GAP);
        for (adj, size, total) in [(&self.hadj, self.area.width(), SPREAD_W), (&self.vadj, self.area.height(), total_height)] {
            let page = f64::from(size.max(1));
            adj.configure(adj.value(), 0.0, f64::from(total).max(page), 40.0, page * 0.9, page);
        }
        self.area.queue_draw();
    }

    fn update_im_location(&self) {
        let r = self.snapshot.borrow().caret_rect(self.buffer.cursor_position());
        let local = gdk::Rectangle::new(r.x() - self.hadj.value() as i32,
            r.y() - self.vadj.value() as i32, r.width(), r.height());
        self.im.set_cursor_location(&local);
    }

    fn reveal_caret(&self) {
        let rect = self.snapshot.borrow().caret_rect(self.buffer.cursor_position());
        self.vadj.clamp_page(f64::from(rect.y()), f64::from(rect.y() + rect.height()));
        self.hadj.clamp_page(f64::from(rect.x()), f64::from(rect.x() + rect.width()));
        self.update_im_location();
        self.area.queue_draw();
    }

    fn draw(&self, cr: &gtk::cairo::Context) {
        let s = self.snapshot.borrow();
        color(&self.area, cr, "window_bg_color", (0.16, 0.16, 0.16));
        let _ = cr.paint();
        let _ = cr.save();
        cr.translate(-self.hadj.value(), -self.vadj.value());
        let clip = cr.clip_extents().unwrap_or((0.0, 0.0, f64::from(SPREAD_W), f64::from(PAGE_H)));
        let row_at = |y: f64| ((y - f64::from(GAP)).max(0.0) / f64::from(PAGE_H + GAP)).floor() as usize;
        let first = row_at(clip.1).saturating_mul(2).saturating_sub(1);
        let end = (row_at(clip.3).saturating_mul(2) + 1).min(s.pages());
        let mut drawn = 0;
        for page in first..end {
            let (x, y) = origin(page);
            if y + f64::from(PAGE_H) < clip.1 || y > clip.3 {
                continue;
            }
            color(&self.area, cr, "view_bg_color", (0.98, 0.98, 0.98));
            cr.rectangle(x, y, f64::from(PAGE_W), f64::from(PAGE_H));
            let _ = cr.fill();
            color(&self.area, cr, "view_fg_color", (0.12, 0.12, 0.12));
            cr.move_to(x + f64::from(PAGE_W) / 2.0 - 4.0, y + f64::from(PAGE_H) - 13.0);
            let _ = cr.show_text(&(page + 1).to_string());
        }
        let selection = self.buffer.selection_bounds().map(|(a, b)| {
            (s.byte_at_char(a.offset()), s.byte_at_char(b.offset()))
        });
        for i in s.line_range(first, end) {
            let p = &s.plan.placements[i];
            let (px, py) = origin(p.page);
            let y = py + f64::from(MARGIN + p.y);
            if y + f64::from(p.height) < clip.1 || y > clip.3 {
                continue;
            }
            let x = px + f64::from(MARGIN);
            drawn += 1;
            let visual = &s.lines[i];
            let line = visual.line();
            if let Some((a, b)) = selection {
                let start = a.max(p.source.start);
                let end = b.min(s.line_end(i));
                if start < end {
                    color(&self.area, cr, "accent_bg_color", (0.25, 0.50, 0.85));
                    let ranges = line.x_ranges((start - visual.base) as i32, (end - visual.base) as i32);
                    for &[start, end] in ranges.as_chunks::<2>().0 {
                        cr.rectangle(x + units(start), y, units(end - start), f64::from(p.height));
                    }
                    let _ = cr.fill();
                }
            }
            color(&self.area, cr, "view_fg_color", (0.12, 0.12, 0.12));
            let (_, logical) = line.pixel_extents();
            cr.move_to(x + visual.x(), y - f64::from(logical.y()));
            pangocairo::functions::show_layout_line(cr, line);
        }
        if self.area.has_focus() {
            let r = s.caret_rect(self.buffer.cursor_position());
            color(&self.area, cr, "view_fg_color", (0.12, 0.12, 0.12));
            cr.rectangle(f64::from(r.x()), f64::from(r.y()), 1.5, f64::from(r.height()));
            let _ = cr.fill();
        }
        let _ = cr.restore();
        self.drawn_lines.set(drawn);
        self.draw_count.set(self.draw_count.get() + 1);
    }

    fn replace_selection(&self, text: &str) {
        self.buffer.begin_user_action();
        self.buffer.delete_selection(false, true);
        self.buffer.insert_at_cursor(text);
        self.buffer.end_user_action();
        self.reveal_caret();
    }

    fn move_to(&self, iter: &gtk::TextIter, extend: bool) {
        if extend {
            let anchor = self.buffer.iter_at_mark(&self.buffer.selection_bound());
            self.buffer.select_range(iter, &anchor);
        } else {
            self.buffer.place_cursor(iter);
        }
        self.reveal_caret();
    }

    fn key(&self, key: gdk::Key, mods: gdk::ModifierType) -> bool {
        use gdk::Key;
        let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
        let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
        if mods.intersects(gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK) {
            return false;
        }
        let mut cursor = self.buffer.iter_at_offset(self.buffer.cursor_position());
        if ctrl {
            match key {
                Key::a | Key::A => self.buffer.select_range(&self.buffer.end_iter(), &self.buffer.start_iter()),
                Key::z | Key::Z if shift => self.buffer.redo(),
                Key::z | Key::Z => self.buffer.undo(),
                Key::y | Key::Y => self.buffer.redo(),
                Key::c | Key::C => self.buffer.copy_clipboard(&self.area.clipboard()),
                Key::x | Key::X => self.buffer.cut_clipboard(&self.area.clipboard(), true),
                Key::v | Key::V => self.buffer.paste_clipboard(&self.area.clipboard(), None, true),
                Key::Home => self.move_to(&self.buffer.start_iter(), shift),
                Key::End => self.move_to(&self.buffer.end_iter(), shift),
                _ => return false,
            }
            self.reveal_caret();
            return true;
        }
        match key {
            Key::Left | Key::Right => {
                if !shift {
                    if let Some((a, b)) = self.buffer.selection_bounds() {
                        self.move_to(if key == Key::Left { &a } else { &b }, false);
                        return true;
                    }
                }
                if key == Key::Left { cursor.backward_cursor_position(); }
                else { cursor.forward_cursor_position(); }
                self.move_to(&cursor, shift);
            }
            Key::Up | Key::Down | Key::Home | Key::End => {
                let offset = {
                    let s = self.snapshot.borrow();
                    let byte = s.byte_at_char(cursor.offset());
                    let i = s.line_at_byte(byte);
                    match key {
                        Key::Home => s.char_at_byte(s.plan.placements[i].source.start),
                        Key::End => s.char_at_byte(s.line_end(i)),
                        Key::Up => s.hit_line(i.saturating_sub(1), s.caret_x(i, byte)),
                        _ => s.hit_line((i + 1).min(s.lines.len() - 1), s.caret_x(i, byte)),
                    }
                };
                self.move_to(&self.buffer.iter_at_offset(offset), shift);
            }
            Key::BackSpace | Key::Delete => {
                self.buffer.begin_user_action();
                if !self.buffer.delete_selection(false, true) {
                    if key == Key::BackSpace {
                        self.buffer.backspace(&mut cursor, true, true);
                    } else {
                        let mut end = self.buffer.iter_at_offset(cursor.offset());
                        end.forward_cursor_position();
                        self.buffer.delete(&mut cursor, &mut end);
                    }
                }
                self.buffer.end_user_action();
                self.reveal_caret();
            }
            Key::Return | Key::KP_Enter => self.replace_selection("\n"),
            _ => {
                // Normally the input method handles printable keys. This is a fallback.
                let Some(ch) = key.to_unicode().filter(|ch| !ch.is_control()) else { return false; };
                self.replace_selection(&ch.to_string());
            }
        }
        true
    }
}

fn fixture() -> String {
    "Elisa arrivò al ponte prima dell’alba. Il fiume era gonfio, e sulle rive gli alberi avevano ancora il colore della notte. ".repeat(65)
        + "\n\nUna seconda scena. È e\u{301} 🌱.\n"
}

fn make_buffer(large: bool) -> gtk::TextBuffer {
    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_enable_undo(false);
    buffer.set_text(&if large { stesura_pagination_spike::sample::manuscript(true) } else { fixture() });
    buffer.set_enable_undo(true);
    buffer.place_cursor(&buffer.start_iter());
    buffer
}

fn build(app: &adw::Application, report: Option<Rc<RefCell<File>>>, large: bool) {
    let buffer = make_buffer(large);
    let state = Surface::new(buffer.clone());
    let continuous = gtk::TextView::builder()
        .buffer(&buffer)
        .wrap_mode(gtk::WrapMode::WordChar)
        .left_margin(40)
        .right_margin(40)
        .top_margin(24)
        .bottom_margin(24)
        .build();
    let continuous_scroll = gtk::ScrolledWindow::builder().child(&continuous).build();
    let stack = gtk::Stack::new();
    stack.add_named(&state.viewport, Some("pages"));
    stack.add_named(&continuous_scroll, Some("continuous"));
    stack.set_visible_child_name("pages");
    stack.set_vexpand(true);
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new("Stesura", "Editable facing-page experiment")));
    let toggle = gtk::ToggleButton::with_label("Pages");
    toggle.set_active(true);
    header.pack_start(&toggle);
    let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
    layout.append(&header);
    layout.append(&stack);
    let window = adw::ApplicationWindow::builder()
        .application(app).title("Stesura facing pages spike").default_width(960).default_height(740).build();
    window.set_content(Some(&layout));
    let weak = Rc::downgrade(&state);
    toggle.connect_toggled(move |button| {
        if let Some(state) = weak.upgrade() {
            if button.is_active() {
                stack.set_visible_child_name("pages");
                state.area.grab_focus();
                state.reveal_caret();
            } else {
                stack.set_visible_child_name("continuous");
                continuous.grab_focus();
                continuous.scroll_mark_onscreen(&state.buffer.get_insert());
            }
        }
    });
    let action = gio::SimpleAction::new("toggle-pages", None);
    action.connect_activate(move |_, _| toggle.set_active(!toggle.is_active()));
    window.add_action(&action);
    app.set_accels_for_action("win.toggle-pages", &["<Ctrl><Shift>p"]);
    if let Some(report) = report {
        let capture = gio::SimpleAction::new("capture-test-state", None);
        let b = state.buffer.clone();
        capture.connect_activate(move |_, _| {
            let text = content(&b);
            let cursor = b.cursor_position();
            let anchor = b.iter_at_mark(&b.selection_bound()).offset();
            // The test report is length-prefixed UTF-8 so it preserves every byte.
            let mut file = report.borrow_mut();
            let result = writeln!(file, "{} {} {}", text.len(), cursor, anchor)
                .and_then(|_| file.write_all(text.as_bytes()))
                .and_then(|_| file.write_all(b"\n"))
                .and_then(|_| file.flush());
            if let Err(error) = result { eprintln!("capture failed: {error}"); }
        });
        window.add_action(&capture);
        app.set_accels_for_action("win.capture-test-state", &["<Ctrl><Alt>s"]);
        let finish = gio::SimpleAction::new("finish-test", None);
        let weak = window.downgrade();
        finish.connect_activate(move |_, _| {
            if let Some(window) = weak.upgrade() { window.close(); }
        });
        window.add_action(&finish);
        app.set_accels_for_action("win.finish-test", &["<Ctrl><Alt>q"]);
    }
    let owner = state.clone();
    window.connect_destroy(move |_| {
        owner.im.focus_out();
    });
    window.present();
    state.area.grab_focus();
    state.reveal_caret();
}

pub fn run(large: bool) {
    run_app(None, large);
}

pub fn run_e2e(path: &Path) -> std::io::Result<()> {
    let report = std::fs::OpenOptions::new().create_new(true).write(true).open(path)?;
    run_app(Some(Rc::new(RefCell::new(report))), false);
    Ok(())
}

fn run_app(report: Option<Rc<RefCell<File>>>, large: bool) {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.FacingPagesSpike")
        .flags(gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(move |app| build(app, report.clone(), large));
    app.run_with_args(&["stesura-facing-pages-spike"]);
}

pub fn smoke() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    adw::init()?;
    let buffer = make_buffer(false);
    let state = Surface::new(buffer.clone());
    let original = content(&buffer);
    let (a, b, point, hit_expected) = {
        let s = state.snapshot.borrow();
        let i = s.plan.placements.windows(2).position(|w| w[0].page != w[1].page).unwrap() + 1;
        let cut = s.plan.placements[i].source.start;
        assert!(cut < original.find('\n').unwrap());
        let offset = s.char_at_byte(cut);
        let p = &s.plan.placements[i];
        let (px, py) = origin(p.page);
        (offset - 3, offset + 3,
         (px + f64::from(MARGIN) + s.caret_x(i, cut), py + f64::from(MARGIN + p.y) + 2.0),
         offset)
    };
    let window = gtk::Window::builder().default_width(960).default_height(740).child(&state.viewport).build();
    window.present();
    crate::geometry::settle();
    assert!(state.area.is_mapped());
    assert_eq!(state.snapshot.borrow().hit(point.0, point.1), Some(hit_expected));
    // Both editing modes must refer to the same selection and text history.
    let native = gtk::TextView::builder().buffer(&buffer).build();
    buffer.select_range(&buffer.iter_at_offset(b), &buffer.iter_at_offset(a));
    assert_eq!(native.buffer().selection_bounds().map(|(a,b)| (a.offset(),b.offset())), Some((a,b)));
    let expected = {
        let s = state.snapshot.borrow();
        format!("{}È 🌱{}", &original[..s.byte_at_char(a)], &original[s.byte_at_char(b)..])
    };
    // Exercise the same commit handler used by the interactive surface.
    state.im.emit_by_name::<()>("commit", &[&"È 🌱"]);
    assert_eq!(content(&native.buffer()), expected);
    buffer.undo();
    assert_eq!(content(&buffer), original);
    buffer.redo();
    assert_eq!(content(&buffer), expected);
    let s = state.snapshot.borrow();
    let reconstructed: String = s.plan.placements.iter().map(|p| &s.text[p.source.clone()]).collect();
    assert_eq!(reconstructed, expected);
    assert!(s.pages() > 2);
    drop(s);
    window.close();
    crate::geometry::settle();
    println!("Facing surface smoke: realized draw, cross-page hit/selection, shared native buffer, IM commit signal, undo/redo and exact source coverage.");
    Ok(())
}

pub fn large_smoke() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    adw::init()?;
    let buffer = make_buffer(true);
    let initial = Instant::now();
    let state = Surface::new(buffer.clone());
    let cold_ms = initial.elapsed().as_secs_f64() * 1000.0;
    let window = gtk::Window::builder().default_width(960).default_height(740).child(&state.viewport).build();
    window.present();
    state.area.grab_focus();
    crate::geometry::settle();
    // GTK realization may change the Pango context. Warm the realized context before measuring edits.
    state.refresh();
    crate::geometry::settle();
    assert!(state.area.is_mapped());
    assert!(state.snapshot.borrow().pages() > 500);
    assert!(state.draw_count.get() > 0);
    assert!(state.drawn_lines.get() > 0 && state.drawn_lines.get() < 150);
    assert!(state.area.height() < 1000);
    println!("large editable viewport: {} words; {} pages; {:.2} ms cold; {} painted lines of {}",
        content(&buffer).split_whitespace().count(), state.snapshot.borrow().pages(), cold_ms,
        state.drawn_lines.get(), state.snapshot.borrow().lines.len());
    for name in ["start", "middle", "end"] {
        let mut iter = match name {
            "start" => buffer.start_iter(),
            "middle" => buffer.iter_at_offset(buffer.char_count() / 2),
            _ => {
                let mut end = buffer.end_iter();
                end.backward_chars(3);
                end
            }
        };
        // Choose a point within a nonempty logical paragraph.
        if iter.ends_line() { iter.backward_char(); }
        buffer.place_cursor(&iter);
        state.reveal_caret();
        crate::geometry::settle();
        let prior_draws = state.draw_count.get();
        let now = Instant::now();
        buffer.insert_at_cursor("È 🌱 ");
        let sync_ms = now.elapsed().as_secs_f64() * 1000.0;
        crate::geometry::settle();
        let snap = state.snapshot.borrow();
        assert_eq!(snap.text, content(&buffer));
        let rebuilt: String = snap.plan.placements.iter().map(|p| &snap.text[p.source.clone()]).collect();
        assert_eq!(rebuilt, snap.text);
        assert!(snap.misses <= 1, "one changed paragraph");
        assert!(state.draw_count.get() > prior_draws);
        assert!(state.drawn_lines.get() > 0 && state.drawn_lines.get() < 150);
        println!("large viewport {name}: {sync_ms:.2} ms synchronous buffer mutation/reflow; misses={}; prefix={}; recomputed={}; suffix={}; {} painted lines",
            snap.misses, snap.plan.stats.prefix, snap.plan.stats.recomputed, snap.plan.stats.suffix, state.drawn_lines.get());
    }
    window.close();
    crate::geometry::settle();
    Ok(())
}
