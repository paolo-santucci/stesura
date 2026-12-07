//! Second candidate: native GTK drawing surface with Pango visual lines and a
//! single GtkTextBuffer shared with the continuous GtkTextView.
//! This is an exploratory plain-text editor, not a production text widget.

use adw::prelude::*;
use gtk::{gdk, gio, glib, pango};
use std::{cell::RefCell, fs::File, io::Write, path::Path, rc::Rc};
use stesura_pagination_spike::line_pages::{facing_position, pack, Placement};

const PAGE_W: i32 = 400;
const PAGE_H: i32 = 520;
const MARGIN: i32 = 36;
const GAP: i32 = 16;
const BODY: i32 = PAGE_H - 2 * MARGIN;
const SPREAD_W: i32 = 2 * PAGE_W + 3 * GAP;

struct Snapshot {
    text: String,
    placements: Vec<Placement>,
    lines: Vec<pango::LayoutLine>,
    line_x: Vec<f64>,
    // LayoutLine depends on the originating layout; never mutate it.
    _layout: pango::Layout,
}

impl Snapshot {
    fn new(area: &gtk::DrawingArea, text: String) -> Self {
        let layout = area.create_pango_layout(None);
        let mut font = pango::FontDescription::from_string("Serif");
        font.set_absolute_size(18.0 * f64::from(pango::SCALE));
        layout.set_font_description(Some(&font));
        layout.set_width((PAGE_W - 2 * MARGIN) * pango::SCALE);
        layout.set_wrap(pango::WrapMode::WordChar);
        let measured = crate::line_probe::shape(&layout, &text);
        let placements = pack(&measured, text.len(), BODY).expect("fixture lines fit page body");
        let lines = layout.lines_readonly();
        let mut iter = layout.iter();
        let mut line_x = Vec::with_capacity(lines.len());
        loop {
            let (_, logical) = iter.line_extents();
            line_x.push(units(logical.x()));
            if !iter.next_line() {
                break;
            }
        }
        assert_eq!(lines.len(), line_x.len());
        Self { text, placements, lines, line_x, _layout: layout }
    }

    fn pages(&self) -> usize {
        self.placements.last().map_or(1, |p| p.page + 1)
    }

    fn byte_at_char(&self, offset: i32) -> usize {
        self.text.char_indices().nth(offset.max(0) as usize)
            .map_or(self.text.len(), |(byte, _)| byte)
    }

    fn char_at_byte(&self, byte: usize) -> i32 {
        self.text[..byte].chars().count() as i32
    }

    fn line_at_byte(&self, byte: usize) -> usize {
        self.placements.partition_point(|p| p.source.start <= byte)
            .saturating_sub(1)
    }

    fn line_end(&self, i: usize) -> usize {
        (self.lines[i].start_index() + self.lines[i].length()) as usize
    }

    fn caret_x(&self, i: usize, byte: usize) -> f64 {
        let index = byte.clamp(self.placements[i].source.start, self.line_end(i));
        self.line_x[i] + units(self.lines[i].index_to_x(index as i32, false))
    }

    fn hit_line(&self, i: usize, x: f64) -> i32 {
        let relative = ((x - self.line_x[i]) * f64::from(pango::SCALE)).round() as i32;
        let hit = self.lines[i].x_to_index(relative);
        let byte = (hit.index().max(0) as usize).min(self.line_end(i));
        let offset = self.char_at_byte(byte) + hit.trailing();
        offset.min(self.char_at_byte(self.line_end(i)))
    }

    fn hit(&self, x: f64, y: f64) -> Option<i32> {
        self.placements.iter().enumerate().find_map(|(i, p)| {
            let (px, py) = origin(p.page);
            let line_y = py + f64::from(MARGIN + p.y);
            (x >= px && x < px + f64::from(PAGE_W)
                && y >= line_y && y < line_y + f64::from(p.height))
                .then(|| self.hit_line(i, x - px - f64::from(MARGIN)))
        })
    }

    fn caret_rect(&self, offset: i32) -> gdk::Rectangle {
        let byte = self.byte_at_char(offset);
        let i = self.line_at_byte(byte);
        let p = &self.placements[i];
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
    scroll: gtk::ScrolledWindow,
    im: gtk::IMMulticontext,
    snapshot: RefCell<Snapshot>,
}

impl Surface {
    fn new(buffer: gtk::TextBuffer) -> Rc<Self> {
        let area = gtk::DrawingArea::builder()
            .focusable(true)
            .content_width(SPREAD_W)
            .build();
        let scroll = gtk::ScrolledWindow::builder().child(&area).build();
        let im = gtk::IMMulticontext::new();
        im.set_client_widget(Some(&area));
        // Commit-only spike: full preedit/surrounding text remains a gate.
        im.set_use_preedit(false);
        let snapshot = Snapshot::new(&area, content(&buffer));
        let state = Rc::new(Self { buffer, area, scroll, im, snapshot: RefCell::new(snapshot) });
        state.bind();
        state.refresh();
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
                let offset = state.snapshot.borrow().hit(x, y);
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
        let snapshot = Snapshot::new(&self.area, content(&self.buffer));
        let (row, _) = facing_position(snapshot.pages() - 1);
        self.area.set_content_height(GAP + (row as i32 + 1) * (PAGE_H + GAP));
        *self.snapshot.borrow_mut() = snapshot;
        self.area.queue_draw();
        self.reveal_caret();
    }

    fn reveal_caret(&self) {
        let rect = self.snapshot.borrow().caret_rect(self.buffer.cursor_position());
        self.im.set_cursor_location(&rect);
        self.scroll.vadjustment().clamp_page(f64::from(rect.y()), f64::from(rect.y() + rect.height()));
        self.scroll.hadjustment().clamp_page(f64::from(rect.x()), f64::from(rect.x() + rect.width()));
        self.area.queue_draw();
    }

    fn draw(&self, cr: &gtk::cairo::Context) {
        let s = self.snapshot.borrow();
        color(&self.area, cr, "window_bg_color", (0.16, 0.16, 0.16));
        let _ = cr.paint();
        let clip = cr.clip_extents().unwrap_or((0.0, 0.0, f64::from(SPREAD_W), f64::MAX));
        for page in 0..s.pages() {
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
        for (i, p) in s.placements.iter().enumerate() {
            let (px, py) = origin(p.page);
            let y = py + f64::from(MARGIN + p.y);
            if y + f64::from(p.height) < clip.1 || y > clip.3 {
                continue;
            }
            let x = px + f64::from(MARGIN);
            let line = &s.lines[i];
            if let Some((a, b)) = selection {
                let start = a.max(p.source.start);
                let end = b.min(s.line_end(i));
                if start < end {
                    color(&self.area, cr, "accent_bg_color", (0.25, 0.50, 0.85));
                    let ranges = line.x_ranges(start as i32, end as i32);
                    for &[start, end] in ranges.as_chunks::<2>().0 {
                        cr.rectangle(x + units(start), y, units(end - start), f64::from(p.height));
                    }
                    let _ = cr.fill();
                }
            }
            color(&self.area, cr, "view_fg_color", (0.12, 0.12, 0.12));
            let (_, logical) = line.pixel_extents();
            cr.move_to(x + s.line_x[i], y - f64::from(logical.y()));
            pangocairo::functions::show_layout_line(cr, line);
        }
        if self.area.has_focus() {
            let r = s.caret_rect(self.buffer.cursor_position());
            color(&self.area, cr, "view_fg_color", (0.12, 0.12, 0.12));
            cr.rectangle(f64::from(r.x()), f64::from(r.y()), 1.5, f64::from(r.height()));
            let _ = cr.fill();
        }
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
                        Key::Home => s.char_at_byte(s.placements[i].source.start),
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

fn make_buffer() -> gtk::TextBuffer {
    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_enable_undo(false);
    buffer.set_text(&fixture());
    buffer.set_enable_undo(true);
    buffer.place_cursor(&buffer.start_iter());
    buffer
}

fn build(app: &adw::Application, report: Option<Rc<RefCell<File>>>) {
    let buffer = make_buffer();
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
    stack.add_named(&state.scroll, Some("pages"));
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

pub fn run() {
    run_app(None);
}

pub fn run_e2e(path: &Path) -> std::io::Result<()> {
    let report = std::fs::OpenOptions::new().create_new(true).write(true).open(path)?;
    run_app(Some(Rc::new(RefCell::new(report))));
    Ok(())
}

fn run_app(report: Option<Rc<RefCell<File>>>) {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.FacingPagesSpike")
        .flags(gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(move |app| build(app, report.clone()));
    app.run_with_args(&["stesura-facing-pages-spike"]);
}

pub fn smoke() -> Result<(), Box<dyn std::error::Error>> {
    gtk::init()?;
    adw::init()?;
    let buffer = make_buffer();
    let state = Surface::new(buffer.clone());
    let original = content(&buffer);
    let (a, b, point, hit_expected) = {
        let s = state.snapshot.borrow();
        let i = s.placements.windows(2).position(|w| w[0].page != w[1].page).unwrap() + 1;
        let cut = s.placements[i].source.start;
        assert!(cut < original.find('\n').unwrap());
        let offset = s.char_at_byte(cut);
        let p = &s.placements[i];
        let (px, py) = origin(p.page);
        (offset - 3, offset + 3,
         (px + f64::from(MARGIN) + s.caret_x(i, cut), py + f64::from(MARGIN + p.y) + 2.0),
         offset)
    };
    let window = gtk::Window::builder().default_width(960).default_height(740).child(&state.scroll).build();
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
    let reconstructed: String = s.placements.iter().map(|p| &s.text[p.source.clone()]).collect();
    assert_eq!(reconstructed, expected);
    assert!(s.pages() > 2);
    drop(s);
    window.close();
    crate::geometry::settle();
    println!("Facing surface smoke: realized draw, cross-page hit/selection, shared native buffer, IM commit signal, undo/redo and exact source coverage.");
    Ok(())
}
