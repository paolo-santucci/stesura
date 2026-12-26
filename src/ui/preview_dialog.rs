//! The preview: the pages of the book as the PDF will have them (FR-29, PAG-05).
//!
//! <!-- CANON GAP: no mockup shows a preview. Decision: 2026-12-26, one page at a
//!      time in an `AdwDialog`, with the page number at the bottom and Export… in
//!      the header. -->
//!
//! Typst lays out the whole book on every run, so the pages come in windows of
//! [`WINDOW`]: the one of the page on screen, then the next before it is needed.
//! One run at a time; a run for pages nobody waits for any more is stopped.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gdk, gio, glib};
use stesura_core::export::{CancelFlag, Composition, ExportError, RenderedPages, Typst};

use super::output_text;
use super::output_tools::BookSnapshot;

/// Pages drawn in one run.
const WINDOW: usize = 24;
/// From this page of a window on, the next window is drawn ahead.
const AHEAD_FROM: usize = 12;
const DIALOG_WIDTH: i32 = 620;
const DIALOG_HEIGHT: i32 = 820;
const SPACING: i32 = 12;
/// Desk around the page.
const PAGE_MARGIN: i32 = 24;
/// Width over height of the 6 x 9 in page of the export.
const PAGE_RATIO: f32 = 6.0 / 9.0;

const PAGE: &str = "page";
const LOADING: &str = "loading";
const FAILED: &str = "failed";

/// The preview of one book. The text is the one of the moment it was opened.
pub(super) struct PreviewDialog {
    dialog: adw::Dialog,
    stack: gtk::Stack,
    picture: gtk::Picture,
    status: adw::StatusPage,
    number: gtk::SpinButton,
    of_total: gtk::Label,
    previous: gtk::Button,
    next: gtk::Button,
    kept: adw::Banner,
    app: gio::Application,
    typst: Typst,
    book: Arc<BookSnapshot>,
    /// Built by the first run and used again by the others.
    composition: RefCell<Option<Arc<Composition>>>,
    /// The page on screen, from 1.
    page: Cell<usize>,
    /// The pages of the book; 0 until the first run tells it.
    total: Cell<usize>,
    /// PNG files by window.
    windows: RefCell<BTreeMap<usize, Vec<glib::Bytes>>>,
    /// The window being drawn.
    running: RefCell<Option<(usize, CancelFlag)>>,
    open: Cell<bool>,
}

/// The window that holds `page`.
fn window_of(page: usize) -> usize {
    (page - 1) / WINDOW
}

/// The window to draw now: the one of `page` when it is missing, else the next
/// one when the reader is on the way to it.
fn wanted(page: usize, total: usize, has: impl Fn(usize) -> bool) -> Option<usize> {
    let here = window_of(page);
    if !has(here) {
        return Some(here);
    }
    let next = here + 1;
    let near = (page - 1) % WINDOW >= AHEAD_FROM;
    let exists = next * WINDOW < total;
    (near && exists && !has(next)).then_some(next)
}

impl PreviewDialog {
    /// Builds the preview of `book`. `export` runs after the Export… button has
    /// closed it.
    pub(super) fn new(
        book: BookSnapshot,
        typst: Typst,
        app: &gio::Application,
        export: impl Fn() + 'static,
    ) -> Rc<Self> {
        let picture = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::Contain)
            .can_shrink(true)
            .build();
        picture.add_css_class("page-sheet");
        // Gives the picture the shape of a page, so that its edge is the page's.
        let sheet = gtk::AspectFrame::builder()
            .ratio(PAGE_RATIO)
            .obey_child(false)
            .child(&picture)
            .margin_top(PAGE_MARGIN)
            .margin_bottom(PAGE_MARGIN)
            .margin_start(PAGE_MARGIN)
            .margin_end(PAGE_MARGIN)
            .build();
        let status = adw::StatusPage::builder()
            .icon_name("dialog-error-symbolic")
            .title(gettext("No preview"))
            .build();
        let again = gtk::Button::builder()
            .label(pgettext("save banner action", "Try Again"))
            .halign(gtk::Align::Center)
            .build();
        again.add_css_class("pill");
        status.set_child(Some(&again));
        status.add_css_class("desk-message");
        // The stack has the focus and not the page in it, so that the keys work
        // from the start, while the first pages are still drawn.
        let stack = gtk::Stack::builder()
            .vexpand(true)
            .focusable(true)
            .accessible_role(gtk::AccessibleRole::Group)
            .build();
        stack.set_widget_name("preview-page");
        stack.add_css_class("page-surface");
        stack.add_css_class("preview-pages");
        stack.add_named(&loading(), Some(LOADING));
        stack.add_named(&sheet, Some(PAGE));
        stack.add_named(&status, Some(FAILED));

        let number = gtk::SpinButton::with_range(1.0, 1.0, 1.0);
        number.set_width_chars(4);
        number.update_property(&[gtk::accessible::Property::Label(&gettext("Page number"))]);
        let of_total = gtk::Label::new(None);
        let previous = step_button("go-previous-symbolic", &gettext("Previous page"));
        let next = step_button("go-next-symbolic", &gettext("Next page"));
        let bar = gtk::ActionBar::new();
        bar.pack_start(&previous);
        bar.pack_end(&next);
        let place = gtk::Box::new(gtk::Orientation::Horizontal, SPACING / 2);
        place.append(&number);
        place.append(&of_total);
        bar.set_center_widget(Some(&place));

        let export_button = gtk::Button::with_label(&gettext("Export…"));
        let header = adw::HeaderBar::new();
        header.pack_start(&export_button);
        let kept = adw::Banner::new(&gettext(
            "Some passages are printed as they are in the file, because Stesura does not know their format",
        ));
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.add_top_bar(&kept);
        toolbar.set_content(Some(&stack));
        toolbar.add_bottom_bar(&bar);
        let dialog = adw::Dialog::builder()
            .title(gettext("Preview"))
            .content_width(DIALOG_WIDTH)
            .content_height(DIALOG_HEIGHT)
            .child(&toolbar)
            .focus_widget(&stack)
            .build();

        let this = Rc::new(Self {
            dialog,
            stack,
            picture,
            status,
            number,
            of_total,
            previous,
            next,
            kept,
            app: app.clone(),
            typst,
            book: Arc::new(book),
            composition: RefCell::new(None),
            page: Cell::new(1),
            total: Cell::new(0),
            windows: RefCell::default(),
            running: RefCell::new(None),
            open: Cell::new(false),
        });
        this.connect(&again, &export_button, export);
        this
    }

    fn connect(
        self: &Rc<Self>,
        again: &gtk::Button,
        export_button: &gtk::Button,
        export: impl Fn() + 'static,
    ) {
        let weak = Rc::downgrade(self);
        let on = |handler: fn(&Rc<Self>)| {
            let weak = weak.clone();
            move |_: &gtk::Button| {
                if let Some(this) = weak.upgrade() {
                    handler(&this);
                }
            }
        };
        again.connect_clicked(on(Self::show));
        self.previous
            .connect_clicked(on(|this| this.go_to(this.page.get().saturating_sub(1))));
        self.next
            .connect_clicked(on(|this| this.go_to(this.page.get() + 1)));
        export_button.connect_clicked({
            let weak = weak.clone();
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.close();
                    export();
                }
            }
        });
        self.number.connect_value_changed({
            let weak = weak.clone();
            move |number| {
                if let Some(this) = weak.upgrade() {
                    this.go_to(number.value_as_int().max(1) as usize);
                }
            }
        });
        self.dialog.connect_closed({
            let weak = weak.clone();
            move |_| {
                if let Some(this) = weak.upgrade() {
                    this.open.set(false);
                    this.stop();
                }
            }
        });
        // Page Up and Page Down turn the page wherever the focus is; the number
        // field would count the other way. Home and End stay with the field.
        self.dialog.add_controller(page_keys(
            &weak,
            gtk::PropagationPhase::Capture,
            |key, page, _| match key {
                gdk::Key::Page_Up | gdk::Key::KP_Page_Up => Some(page.saturating_sub(1)),
                gdk::Key::Page_Down | gdk::Key::KP_Page_Down => Some(page + 1),
                _ => None,
            },
        ));
        self.stack.add_controller(page_keys(
            &weak,
            gtk::PropagationPhase::Bubble,
            |key, page, total| match key {
                gdk::Key::Home | gdk::Key::KP_Home => Some(1),
                gdk::Key::End | gdk::Key::KP_End => Some(total),
                gdk::Key::Left | gdk::Key::KP_Left => Some(page.saturating_sub(1)),
                gdk::Key::Right | gdk::Key::KP_Right => Some(page + 1),
                _ => None,
            },
        ));
    }

    /// Shows the dialog over `parent` and starts to draw.
    pub(super) fn present(self: &Rc<Self>, parent: &impl IsA<gtk::Widget>) {
        self.open.set(true);
        self.show();
        self.dialog.present(Some(parent));
    }

    /// Closes the dialog and stops the run.
    pub(super) fn close(&self) {
        self.dialog.force_close();
    }

    pub(super) fn is_open(&self) -> bool {
        self.open.get()
    }

    /// Turns to `page`, or to the nearest one there is.
    pub(super) fn go_to(self: &Rc<Self>, page: usize) {
        let total = self.total.get();
        if total == 0 {
            return;
        }
        let page = page.clamp(1, total);
        if page != self.page.replace(page) {
            self.show();
        }
    }

    /// The page on screen and the total, once the page is drawn; for the smoke.
    pub(super) fn shown(&self) -> Option<(usize, usize)> {
        let drawn = self.stack.visible_child_name().as_deref() == Some(PAGE);
        drawn.then(|| (self.page.get(), self.total.get()))
    }

    /// Shows the page the reader is on, or that it is on its way.
    fn show(self: &Rc<Self>) {
        let (page, total) = (self.page.get(), self.total.get());
        self.number.set_sensitive(total > 0);
        self.previous.set_sensitive(page > 1);
        self.next.set_sensitive(page < total);
        if total > 0 {
            self.number.set_range(1.0, total as f64);
            self.number.set_value(page as f64);
            let of = pgettext("page number field", "of {total}");
            self.of_total
                .set_label(&of.replace("{total}", &total.to_string()));
        }
        let drawn = self
            .windows
            .borrow()
            .get(&window_of(page))
            .and_then(|pages| pages.get((page - 1) % WINDOW).cloned());
        match drawn.map(|png| gdk::Texture::from_bytes(&png)) {
            Some(Ok(texture)) => {
                let spoken = gettext("Page {page} of {total}")
                    .replace("{page}", &page.to_string())
                    .replace("{total}", &total.to_string());
                self.picture.set_paintable(Some(&texture));
                self.picture.set_alternative_text(Some(&spoken));
                self.stack
                    .update_property(&[gtk::accessible::Property::Label(&spoken)]);
                self.stack.set_visible_child_name(PAGE);
            }
            Some(Err(_)) => {
                self.windows.borrow_mut().remove(&window_of(page));
                self.fail(&ExportError::Compiler(String::new()));
                return;
            }
            None => self.stack.set_visible_child_name(LOADING),
        }
        self.draw_wanted();
    }

    /// Starts the run the reader needs next, if it is not the one that runs.
    fn draw_wanted(self: &Rc<Self>) {
        let page = self.page.get();
        let has = |window: usize| self.windows.borrow().contains_key(&window);
        let Some(window) = wanted(page, self.total.get(), has) else {
            return;
        };
        let current = self.running.borrow().as_ref().map(|(window, _)| *window);
        // A run for later pages goes on while the page on screen is there.
        if current == Some(window) || (current.is_some() && has(window_of(page))) {
            return;
        }
        self.stop();
        let cancel = CancelFlag::default();
        self.running.replace(Some((window, cancel.clone())));
        let (typst, book) = (self.typst.clone(), self.book.clone());
        let ready = self.composition.borrow().clone();
        let run = gio::spawn_blocking(move || {
            let composition = ready.unwrap_or_else(|| Arc::new(book.compose()));
            let pages = typst.render_pages(&composition, window * WINDOW + 1, WINDOW, &cancel);
            (composition, pages)
        });
        // Keeps the process until the compiler is gone and its files with it.
        let hold = self.app.hold();
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let finished = run.await;
            drop(hold);
            let Some(this) = weak.upgrade() else {
                return;
            };
            match finished {
                Ok((composition, pages)) => {
                    this.kept.set_revealed(composition.kept_passages() > 0);
                    this.composition.replace(Some(composition));
                    this.receive(window, pages);
                }
                Err(_) => this.receive(window, Err(ExportError::Compiler(String::new()))),
            }
        });
    }

    /// Takes the pages of `window`, unless that run was given up.
    fn receive(self: &Rc<Self>, window: usize, pages: Result<RenderedPages, ExportError>) {
        // Whoever stopped the run has already put another in its place.
        if matches!(pages, Err(ExportError::Cancelled)) {
            return;
        }
        let expected = self.running.borrow().as_ref().map(|(window, _)| *window);
        if expected == Some(window) {
            self.running.replace(None);
        }
        let here = window_of(self.page.get());
        match pages {
            Ok(drawn) => {
                self.total.set(drawn.total);
                let mut windows = self.windows.borrow_mut();
                windows.insert(
                    window,
                    drawn
                        .pages
                        .into_iter()
                        .map(glib::Bytes::from_owned)
                        .collect(),
                );
                // A window is about 15 MB: only the neighbours of the reader stay.
                windows.retain(|kept, _| kept.abs_diff(here) <= 1);
            }
            // Pages drawn ahead are asked for again when they are needed.
            Err(_) if window != here => return,
            Err(error) => return self.fail(&error),
        }
        if self.open.get() {
            self.show();
        }
    }

    fn fail(&self, error: &ExportError) {
        self.status
            .set_description(Some(&output_text::failure(error)));
        self.stack.set_visible_child_name(FAILED);
    }

    fn stop(&self) {
        if let Some((_, cancel)) = self.running.take() {
            cancel.cancel();
        }
    }
}

/// A controller that turns to the page `target` gives for a key, the page on
/// screen and the total.
fn page_keys(
    preview: &Weak<PreviewDialog>,
    phase: gtk::PropagationPhase,
    target: fn(gdk::Key, usize, usize) -> Option<usize>,
) -> gtk::EventControllerKey {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(phase);
    let preview = preview.clone();
    keys.connect_key_pressed(move |_, key, _, modifiers| {
        let plain = !modifiers.intersects(
            gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::SHIFT_MASK
                | gdk::ModifierType::ALT_MASK,
        );
        let Some(this) = preview.upgrade().filter(|_| plain) else {
            return glib::Propagation::Proceed;
        };
        let Some(page) = target(key, this.page.get(), this.total.get()) else {
            return glib::Propagation::Proceed;
        };
        this.go_to(page);
        glib::Propagation::Stop
    });
    keys
}

fn step_button(icon: &str, label: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name(icon)
        .tooltip_text(label)
        .sensitive(false)
        .build();
    button.update_property(&[gtk::accessible::Property::Label(label)]);
    button
}

/// What stands in for the page while it is drawn.
fn loading() -> gtk::Box {
    let column = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(SPACING)
        .valign(gtk::Align::Center)
        .build();
    column.add_css_class("desk-message");
    let spinner = adw::Spinner::new();
    spinner.set_size_request(32, 32);
    column.append(&spinner);
    column.append(&gtk::Label::new(Some(&gettext("Composing the pages…"))));
    column
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_of_the_page_on_screen_comes_first() {
        assert_eq!(wanted(1, 0, |_| false), Some(0));
        assert_eq!(wanted(WINDOW, 100, |_| false), Some(0));
        assert_eq!(wanted(WINDOW + 1, 100, |window| window == 0), Some(1));
    }

    #[test]
    fn the_next_window_is_drawn_once_the_reader_is_halfway() {
        let first = |window| window == 0;
        assert_eq!(wanted(AHEAD_FROM, 100, first), None);
        assert_eq!(wanted(AHEAD_FROM + 1, 100, first), Some(1));
        assert_eq!(wanted(AHEAD_FROM + 1, 100, |_| true), None);
    }

    #[test]
    fn nothing_is_drawn_past_the_end_of_the_book() {
        assert_eq!(wanted(WINDOW, WINDOW, |window| window == 0), None);
        assert_eq!(wanted(WINDOW, WINDOW + 1, |window| window == 0), Some(1));
    }
}
