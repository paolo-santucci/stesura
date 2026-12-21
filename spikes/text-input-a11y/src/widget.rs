//! GTK probe widget (`ProbeTextWidget`) for experiment (c): input-method integration.
//!
//! The widget owns a [`TextModel`] and draws it with a Pango layout. The input method
//! context is injected at construction (AD-05) so tests can substitute a recording fake
//! for the real `GtkIMMulticontext`. Preedit text lives only in the widget: it is spliced
//! into the layout for display and is never written to the model; only `commit` edits it.
//!
//! Accessibility (`AccessibleText`) lives in the `accessible` module.

use std::cell::{OnceCell, RefCell};

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, graphene, pango};

use crate::text_model::{byte_to_scalar, scalar_to_byte, TextModel};

/// Minimum natural width requested by the widget, in pixels.
const MIN_WIDTH: i32 = 240;

/// Inline composition owned by the widget; never part of the model.
#[derive(Debug, Default, Clone)]
struct Preedit {
    text: String,
    attrs: Option<pango::AttrList>,
    /// Cursor position inside `text`, in characters, as reported by the input method.
    cursor: usize,
}

pub(crate) mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ProbeTextWidget {
        pub(crate) model: RefCell<TextModel>,
        pub(super) preedit: RefCell<Option<Preedit>>,
        pub(super) im: OnceCell<gtk::IMContext>,
        pub(crate) published: RefCell<crate::accessible::Published>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ProbeTextWidget {
        const NAME: &'static str = "StesuraProbeTextWidget";
        type Type = super::ProbeTextWidget;
        type ParentType = gtk::Widget;
        type Interfaces = (gtk::AccessibleText,);

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("probe-text");
            klass.set_accessible_role(gtk::AccessibleRole::TextBox);
        }
    }

    impl ObjectImpl for ProbeTextWidget {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().set_focusable(true);
        }
    }

    impl WidgetImpl for ProbeTextWidget {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let (_, height) = self.obj().build_layout().0.pixel_size();
            match orientation {
                gtk::Orientation::Horizontal => (MIN_WIDTH, MIN_WIDTH, -1, -1),
                _ => (height, height, -1, -1),
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let (layout, caret_byte) = widget.build_layout();
            let color = widget.color();
            snapshot.append_layout(&layout, &color);
            if !widget.has_focus() {
                return;
            }
            let (strong, _weak) = layout.cursor_pos(caret_byte as i32);
            let caret = graphene::Rect::new(
                pango::units_to_double(strong.x()) as f32,
                pango::units_to_double(strong.y()) as f32,
                1.0,
                pango::units_to_double(strong.height()) as f32,
            );
            snapshot.append_color(&color, &caret);
        }
    }
}

glib::wrapper! {
    /// Single-line text widget that talks to an injected `GtkIMContext`.
    pub struct ProbeTextWidget(ObjectSubclass<imp::ProbeTextWidget>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::AccessibleText, gtk::Buildable, gtk::ConstraintTarget;
}

impl ProbeTextWidget {
    /// Creates the widget bound to `im`, which becomes its input-method client context.
    ///
    /// The signal handlers hold only weak references to the widget, so an `im` that
    /// outlives the widget does not keep it alive.
    pub fn new(im: &gtk::IMContext) -> Self {
        let widget: Self = glib::Object::new();
        widget
            .imp()
            .im
            .set(im.clone())
            .expect("a fresh widget has no input method context");
        im.set_client_widget(Some(&widget));
        widget.connect_im_signals(im);

        let keys = gtk::EventControllerKey::new();
        keys.set_im_context(Some(im));
        keys.connect_key_pressed(glib::clone!(
            #[weak]
            widget,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, _| widget.on_key_pressed(key)
        ));
        widget.add_controller(keys);

        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(glib::clone!(
            #[weak]
            widget,
            move |_| widget.on_focus_changed(true)
        ));
        focus.connect_leave(glib::clone!(
            #[weak]
            widget,
            move |_| widget.on_focus_changed(false)
        ));
        widget.add_controller(focus);

        let click = gtk::GestureClick::new();
        click.connect_pressed(glib::clone!(
            #[weak]
            widget,
            move |_, _, _, _| {
                widget.grab_focus();
            }
        ));
        widget.add_controller(click);
        widget
    }

    /// Replaces the committed text and puts the caret at scalar offset `caret`.
    ///
    /// # Panics
    /// When `caret` exceeds the scalar length of `text`: callers pass fixture values.
    pub fn load(&self, text: &str, caret: usize) {
        let mut model = self.imp().model.borrow_mut();
        *model = TextModel::default();
        model.insert_at_caret(text);
        model
            .set_caret(caret, false)
            .expect("caret is within the loaded text");
        drop(model);
        self.imp().preedit.replace(None);
        self.queue_draw();
        self.notify_accessible_text();
    }

    /// The committed text, without any preedit.
    pub fn text(&self) -> String {
        self.imp().model.borrow().surrounding().0
    }

    /// The composition currently shown inline, if any.
    pub fn preedit(&self) -> Option<String> {
        self.imp().preedit.borrow().as_ref().map(|p| p.text.clone())
    }

    /// Moves the caret to the scalar boundary at UTF-8 `byte` of the committed text.
    ///
    /// Returns `false` and leaves the caret unchanged when `byte` is inside a scalar or
    /// beyond the end; the request is logged, never a panic.
    pub fn place_caret_at_byte(&self, byte: usize) -> bool {
        let text = self.text();
        let Some(scalar) = byte_to_scalar(&text, byte) else {
            eprintln!("probe: byte index {byte} is not a scalar boundary, ignored");
            return false;
        };
        let moved = self
            .imp()
            .model
            .borrow_mut()
            .set_caret(scalar, false)
            .is_ok();
        self.after_change();
        moved
    }

    /// Wires the input-method signals to the model; the preedit never reaches the model.
    fn connect_im_signals(&self, im: &gtk::IMContext) {
        im.connect_preedit_changed(glib::clone!(
            #[weak(rename_to = widget)]
            self,
            move |im| {
                let (text, attrs, cursor) = im.preedit_string();
                let preedit = (!text.is_empty()).then(|| Preedit {
                    text: text.to_string(),
                    attrs: Some(attrs),
                    cursor: usize::try_from(cursor).unwrap_or(0),
                });
                widget.imp().preedit.replace(preedit);
                widget.after_change();
            }
        ));
        im.connect_preedit_end(glib::clone!(
            #[weak(rename_to = widget)]
            self,
            move |_| {
                widget.imp().preedit.replace(None);
                widget.after_change();
            }
        ));
        // A commit ends the composition it answers; the preedit is cleared here so a
        // following preedit-end (or preedit-changed to empty) cannot apply anything twice.
        im.connect_commit(glib::clone!(
            #[weak(rename_to = widget)]
            self,
            move |_, committed| {
                widget.imp().preedit.replace(None);
                widget.imp().model.borrow_mut().insert_at_caret(committed);
                widget.after_change();
            }
        ));
        im.connect_retrieve_surrounding(glib::clone!(
            #[weak(rename_to = widget)]
            self,
            #[upgrade_or]
            false,
            move |im| {
                let (text, caret, anchor) = widget.imp().model.borrow().surrounding();
                let (Ok(caret), Ok(anchor)) = (i32::try_from(caret), i32::try_from(anchor)) else {
                    eprintln!("probe: surrounding text exceeds the i32 index range, not sent");
                    return false;
                };
                im.set_surrounding_with_selection(&text, caret, anchor);
                true
            }
        ));
        // Offsets and counts are characters relative to the caret, as GTK defines them;
        // the model clamps them to the text.
        im.connect_delete_surrounding(glib::clone!(
            #[weak(rename_to = widget)]
            self,
            #[upgrade_or]
            false,
            move |_, offset, n_chars| {
                let removed = widget
                    .imp()
                    .model
                    .borrow_mut()
                    .delete_surrounding(offset, n_chars);
                if removed.is_none() {
                    eprintln!("probe: delete-surrounding({offset}, {n_chars}) removed nothing");
                }
                widget.after_change();
                true
            }
        ));
    }

    fn on_key_pressed(&self, key: gdk::Key) -> glib::Propagation {
        let mut model = self.imp().model.borrow_mut();
        let (text, caret_byte, _) = model.surrounding();
        let caret = byte_to_scalar(&text, caret_byte).expect("model caret is on a boundary");
        let handled = match key {
            gdk::Key::Left => model.set_caret(caret.saturating_sub(1), false).is_ok(),
            gdk::Key::Right => model.set_caret(caret + 1, false).is_ok(),
            gdk::Key::BackSpace => model.delete_surrounding(-1, 1).is_some(),
            _ => false,
        };
        drop(model);
        self.after_change();
        if handled {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    }

    fn on_focus_changed(&self, focused: bool) {
        let im = self.imp().im.get().expect("input method is set in new()");
        if focused {
            im.focus_in();
        } else {
            im.focus_out();
        }
        self.queue_draw();
    }

    /// Redraws and tells the input method where to place its candidate popup.
    fn after_change(&self) {
        self.queue_draw();
        self.notify_accessible_text();
        let (layout, caret_byte) = self.build_layout();
        let (strong, _weak) = layout.cursor_pos(caret_byte as i32);
        let area = gdk::Rectangle::new(
            pango::units_to_double(strong.x()) as i32,
            pango::units_to_double(strong.y()) as i32,
            1,
            pango::units_to_double(strong.height()) as i32,
        );
        self.imp()
            .im
            .get()
            .expect("input method is set in new()")
            .set_cursor_location(&area);
    }

    /// Layout of the committed text with the preedit spliced in at the caret, plus the
    /// byte index in that layout where the visible caret belongs.
    fn build_layout(&self) -> (pango::Layout, usize) {
        let (text, caret_byte, _) = self.imp().model.borrow().surrounding();
        let preedit = self.imp().preedit.borrow();
        let Some(preedit) = preedit.as_ref() else {
            return (self.create_pango_layout(Some(&text)), caret_byte);
        };
        let mut shown = text;
        shown.insert_str(caret_byte, &preedit.text);
        let layout = self.create_pango_layout(Some(&shown));

        let attrs = pango::AttrList::new();
        let mut underline = pango::AttrInt::new_underline(pango::Underline::Single);
        underline.set_start_index(caret_byte as u32);
        underline.set_end_index((caret_byte + preedit.text.len()) as u32);
        attrs.insert(underline);
        if let Some(from_im) = &preedit.attrs {
            attrs.splice(from_im, caret_byte as i32, preedit.text.len() as i32);
        }
        layout.set_attributes(Some(&attrs));

        let inside = scalar_to_byte(&preedit.text, preedit.cursor).unwrap_or(preedit.text.len());
        (layout, caret_byte + inside)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod fake {
        use super::*;
        use std::cell::{Cell, RefCell};

        mod imp {
            use super::*;

            /// Records what the widget tells the input method and serves a scripted preedit.
            #[derive(Default)]
            pub struct FakeIm {
                pub preedit: RefCell<(String, i32)>,
                pub surrounding: RefCell<Option<(String, i32, i32)>>,
                pub has_client: Cell<bool>,
            }

            #[glib::object_subclass]
            impl ObjectSubclass for FakeIm {
                const NAME: &'static str = "StesuraProbeFakeIm";
                type Type = super::FakeIm;
                type ParentType = gtk::IMContext;
            }

            impl ObjectImpl for FakeIm {}

            impl IMContextImpl for FakeIm {
                fn preedit_string(&self) -> (glib::GString, pango::AttrList, i32) {
                    let (text, cursor) = self.preedit.borrow().clone();
                    (text.into(), pango::AttrList::new(), cursor)
                }

                fn set_client_widget<P: IsA<gtk::Widget>>(&self, widget: Option<&P>) {
                    self.has_client.set(widget.is_some());
                }

                fn set_surrounding_with_selection(&self, text: &str, cursor: i32, anchor: i32) {
                    self.surrounding
                        .replace(Some((text.to_owned(), cursor, anchor)));
                }
            }
        }

        glib::wrapper! {
            pub struct FakeIm(ObjectSubclass<imp::FakeIm>) @extends gtk::IMContext;
        }

        impl FakeIm {
            pub fn new() -> Self {
                glib::Object::new()
            }

            pub fn set_preedit(&self, text: &str, cursor: i32) {
                self.imp().preedit.replace((text.to_owned(), cursor));
            }

            pub fn has_client(&self) -> bool {
                self.imp().has_client.get()
            }

            pub fn surrounding(&self) -> Option<(String, i32, i32)> {
                self.imp().surrounding.borrow().clone()
            }
        }
    }

    use fake::FakeIm;

    fn probe(text: &str, caret: usize) -> (FakeIm, ProbeTextWidget) {
        let im = FakeIm::new();
        let widget = ProbeTextWidget::new(im.upcast_ref());
        widget.load(text, caret);
        (im, widget)
    }

    fn change_preedit(im: &FakeIm, text: &str) {
        im.set_preedit(text, text.chars().count() as i32);
        im.emit_by_name::<()>("preedit-changed", &[]);
    }

    fn commit_replaces_preedit_once() {
        let (im, widget) = probe("", 0);
        im.emit_by_name::<()>("preedit-start", &[]);
        change_preedit(&im, "à");
        assert_eq!(widget.preedit().as_deref(), Some("à"));
        assert_eq!(widget.text(), "", "preedit must not enter the model");

        im.emit_by_name::<()>("commit", &[&"è"]);
        im.emit_by_name::<()>("preedit-end", &[]);
        assert_eq!(widget.text(), "è");
        assert_eq!(widget.preedit(), None);
    }

    fn preedit_end_without_commit_keeps_model() {
        let (im, widget) = probe("ab", 1);
        change_preedit(&im, "x");
        im.emit_by_name::<()>("preedit-end", &[]);
        assert_eq!(widget.text(), "ab");
        assert_eq!(widget.preedit(), None);
    }

    fn commit_before_preedit_end_applies_once() {
        let (im, widget) = probe("", 0);
        change_preedit(&im, "e");
        im.emit_by_name::<()>("commit", &[&"è"]);
        assert_eq!(widget.preedit(), None);
        im.emit_by_name::<()>("preedit-end", &[]);
        assert_eq!(widget.text(), "è");
    }

    fn retrieve_surrounding_reports_byte_indices() {
        let (im, widget) = probe("aè🌱b", 2);
        assert!(im.has_client());
        let handled = im.emit_by_name::<bool>("retrieve-surrounding", &[]);
        assert!(handled);
        assert_eq!(im.surrounding(), Some(("aè🌱b".to_string(), 3, 3)));
        assert_eq!(widget.text(), "aè🌱b");
    }

    fn delete_surrounding_is_clamped_to_the_text() {
        let (im, widget) = probe("aè🌱b", 0);
        im.emit_by_name::<bool>("delete-surrounding", &[&-1i32, &2i32]);
        assert_eq!(
            widget.text(),
            "è🌱b",
            "only the char after the caret exists"
        );

        let (im, widget) = probe("aè🌱b", 4);
        im.emit_by_name::<bool>("delete-surrounding", &[&-1i32, &9i32]);
        assert_eq!(widget.text(), "aè🌱");
    }

    fn byte_inside_a_scalar_is_ignored() {
        let (_im, widget) = probe("aè🌱b", 0);
        assert!(
            !widget.place_caret_at_byte(5),
            "byte 5 is inside the seed emoji"
        );
        assert!(!widget.place_caret_at_byte(99));
        assert!(widget.place_caret_at_byte(7));
        assert_eq!(widget.text(), "aè🌱b");
    }

    /// GTK needs one thread that owns the display, so every widget scenario runs from here.
    #[test]
    fn widget_scenarios() {
        gtk::init().expect("a display is required: run under xvfb-run");
        commit_replaces_preedit_once();
        preedit_end_without_commit_keeps_model();
        commit_before_preedit_end_applies_once();
        retrieve_surrounding_reports_byte_indices();
        delete_surrounding_is_clamped_to_the_text();
        byte_inside_a_scalar_is_ignored();
        crate::accessible::tests::scenarios();
    }
}
