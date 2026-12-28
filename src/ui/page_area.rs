//! The place of the text in the window, whichever widget shows it.
//!
//! [`PageArea`] holds the continuous view for the whole life of the book, and
//! over it the pages of a module while they are shown. It owns what belongs to
//! the text and not to one of its widgets: the shortcuts that come before the
//! text's own keys, the popovers that point at the text and whether an input
//! method is composing.

use std::cell::{Cell, OnceCell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib};

use super::manuscript_view::ManuscriptView;
use super::page_keys::PageKeys;
use super::page_surface::PageSurface;

/// Told when a composition starts (`true`) and ends.
type ComposingListener = Rc<dyn Fn(bool)>;
/// Told that the text moved under what points at it, or is shown otherwise.
type Listener = Rc<dyn Fn()>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct PageArea {
        pub(super) continuous: OnceCell<ManuscriptView>,
        /// The pages shown over the continuous view.
        pub(super) pages: RefCell<Option<Rc<dyn PageSurface>>>,
        pub(super) capture: OnceCell<gtk::ShortcutController>,
        pub(super) keys: PageKeys,
        pub(super) composing: Cell<bool>,
        pub(super) composing_listener: RefCell<Option<ComposingListener>>,
        pub(super) scrolled: RefCell<Vec<Listener>>,
        pub(super) shown: RefCell<Vec<Listener>>,
        /// What the surface on screen, and the next one, leave in full ink.
        pub(super) focus: RefCell<Option<Range<i32>>>,
        /// Whether they hold the line of the caret.
        pub(super) line_held: Cell<bool>,
        /// Whether their caret is a block.
        pub(super) block_caret: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PageArea {
        const NAME: &'static str = "StesuraPageArea";
        type Type = super::PageArea;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_accessible_role(gtk::AccessibleRole::Generic);
        }
    }

    impl ObjectImpl for PageArea {
        fn constructed(&self) {
            self.parent_constructed();
            let area = self.obj();
            area.set_hexpand(true);
            area.set_vexpand(true);
            // Clips the page while it is scrolled, not the popovers, which are
            // surfaces of their own.
            area.set_overflow(gtk::Overflow::Hidden);
            let capture = gtk::ShortcutController::new();
            capture.set_scope(gtk::ShortcutScope::Local);
            capture.set_propagation_phase(gtk::PropagationPhase::Capture);
            area.add_controller(capture.clone());
            self.capture
                .set(capture)
                .expect("constructed runs once per instance");
            // Added after the shortcuts, so it has the keys before them. A key of a
            // control inside the text, such as a placeholder, is its own.
            let (open, composing) = (area.downgrade(), area.downgrade());
            area.add_controller(self.keys.controller(
                move || open.upgrade().is_some_and(|area| !area.focus_is_inside()),
                move || composing.upgrade().is_some_and(|area| area.is_composing()),
            ));
        }

        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for PageArea {
        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let (minimum, natural, _, _) =
                self.obj().surface().widget().measure(orientation, for_size);
            (minimum, natural, -1, -1)
        }

        /// Gives the whole area to the surface on screen, and places again the
        /// popovers that are open over it.
        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            let shown = self.obj().surface().widget();
            shown.allocate(width, height, baseline, None);
            let mut child = self.obj().first_child();
            while let Some(widget) = child {
                if let Some(popover) = widget.downcast_ref::<gtk::Popover>() {
                    popover.present();
                }
                child = widget.next_sibling();
            }
        }

        /// The focus of the page is the focus of its text.
        fn grab_focus(&self) -> bool {
            self.obj().surface().text().grab_focus()
        }
    }
}

glib::wrapper! {
    pub struct PageArea(ObjectSubclass<imp::PageArea>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl PageArea {
    /// An area that shows `view`, in a scroller of its own.
    pub(super) fn new(view: &ManuscriptView) -> Self {
        let area: Self = glib::Object::new();
        let scroller = gtk::ScrolledWindow::builder()
            .child(view)
            .hexpand(true)
            .vexpand(true)
            .build();
        scroller.set_parent(&area);
        let set = area.imp().continuous.set(view.clone());
        set.expect("a new area has no view");
        area.follow_scroll(&area.surface().scroll());
        area
    }

    fn follow_scroll(&self, scroll: &gtk::Adjustment) {
        let weak = self.downgrade();
        scroll.connect_value_changed(move |_| {
            if let Some(area) = weak.upgrade() {
                notify(&area.imp().scrolled);
            }
        });
    }

    /// Calls `listener` whenever the text scrolled.
    pub(super) fn connect_scrolled(&self, listener: impl Fn() + 'static) {
        self.imp().scrolled.borrow_mut().push(Rc::new(listener));
    }

    /// Calls `listener` after another surface came on screen.
    pub(super) fn connect_shown(&self, listener: impl Fn() + 'static) {
        self.imp().shown.borrow_mut().push(Rc::new(listener));
    }

    /// The surface on screen.
    pub(super) fn surface(&self) -> Rc<dyn PageSurface> {
        if let Some(pages) = self.imp().pages.borrow().as_ref() {
            return pages.clone();
        }
        Rc::new(self.continuous().clone())
    }

    fn continuous(&self) -> &ManuscriptView {
        self.imp()
            .continuous
            .get()
            .expect("new() sets the continuous view")
    }

    /// Shows `pages` over the continuous view, or the continuous view for
    /// `None`. The text, the caret and the selection are the buffer's, so they
    /// stay; the surface that comes on screen scrolls to the caret, and takes the
    /// focus when the one before it had it.
    pub(super) fn show(&self, pages: Option<Rc<dyn PageSurface>>) {
        let had_focus = self.surface().text().has_focus();
        let hides_continuous = pages.is_some();
        if let Some(pages) = &pages {
            pages.widget().set_parent(self);
            self.follow_scroll(&pages.scroll());
        }
        // The new surface is in place before the old one goes: a widget that
        // leaves with the focus must not send it out of the area.
        let gone = self.imp().pages.replace(pages);
        self.set_composing(false);
        PageSurface::widget(self.continuous()).set_visible(!hides_continuous);
        let shown = self.surface();
        shown.focus_on(self.imp().focus.borrow().clone(), false);
        shown.hold_line(self.imp().line_held.get());
        shown.set_block_caret(self.imp().block_caret.get());
        if had_focus {
            shown.text().grab_focus();
        }
        if let Some(gone) = gone {
            gone.widget().unparent();
        }
        shown.reveal_caret();
        self.queue_resize();
        notify(&self.imp().shown);
    }

    /// [`PageSurface::focus_on`] for the surface on screen and those shown later.
    #[cfg_attr(
        not(feature = "focus-mode"),
        allow(dead_code, reason = "only Focus Mode dims the page")
    )]
    pub(super) fn focus_on(&self, unit: Option<Range<i32>>, fades: bool) {
        self.imp().focus.replace(unit.clone());
        self.surface().focus_on(unit, fades);
    }

    /// [`PageSurface::hold_line`] for the surface on screen and those shown later.
    #[cfg_attr(
        not(feature = "focus-mode"),
        allow(dead_code, reason = "only Focus Mode holds the line")
    )]
    pub(super) fn hold_line(&self, holds: bool) {
        self.imp().line_held.set(holds);
        self.surface().hold_line(holds);
    }

    /// [`PageSurface::set_block_caret`] for the surface on screen and those shown later.
    #[cfg_attr(
        not(feature = "vim-keys"),
        allow(dead_code, reason = "only the Vim keys have a block caret")
    )]
    pub(super) fn set_block_caret(&self, is_block: bool) {
        self.imp().block_caret.set(is_block);
        self.surface().set_block_caret(is_block);
    }

    /// The shortcuts that come before the keys of the text: Undo, Redo and
    /// Ctrl+PageUp/Down.
    pub(super) fn capture_shortcuts(&self) -> &gtk::ShortcutController {
        self.imp()
            .capture
            .get()
            .expect("constructed has run for every instance")
    }

    /// Who takes the keys of the text before the text does.
    pub(super) fn keys(&self) -> &PageKeys {
        &self.imp().keys
    }

    /// Whether the focus is on something inside the text or over it, such as a
    /// mark or a popover, and not on the text itself.
    pub(super) fn focus_is_inside(&self) -> bool {
        let surface = self.surface();
        let other = self
            .focus_child()
            .is_some_and(|child| child != surface.widget());
        other || surface.text().focus_child().is_some()
    }

    /// Whether an input method is composing in the text.
    pub(super) fn is_composing(&self) -> bool {
        self.imp().composing.get()
    }

    /// Set by the surfaces when a composition starts, changes and ends.
    pub(super) fn set_composing(&self, composing: bool) {
        self.imp().composing.set(composing);
        // The borrow ends before the listener runs.
        let listener = self.imp().composing_listener.borrow().clone();
        if let Some(listener) = listener {
            listener(composing);
        }
    }

    /// Calls `listener` at every [`PageArea::set_composing`]. One listener: a
    /// later one replaces it.
    pub(super) fn connect_composing(&self, listener: impl Fn(bool) + 'static) {
        self.imp()
            .composing_listener
            .replace(Some(Rc::new(listener)));
    }

    /// `place` moved to the nearest edge of the area while it is out of sight.
    ///
    /// GTK closes at once a popover that points outside its parent, and the words
    /// typed next would go to the text.
    pub(super) fn within(&self, place: &gdk::Rectangle) -> gdk::Rectangle {
        let (width, height) = (place.width().max(1), place.height().max(1));
        gdk::Rectangle::new(
            place.x().min(self.width() - width).max(0),
            place.y().min(self.height() - height).max(0),
            width,
            height,
        )
    }
}

/// Calls every listener; the borrow ends before the first runs.
fn notify(listeners: &RefCell<Vec<Listener>>) {
    let listeners = listeners.borrow().clone();
    for listener in listeners {
        listener();
    }
}
