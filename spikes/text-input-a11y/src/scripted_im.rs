//! Test-only `gtk::IMContext` that replays scripted input-method sequences.
//!
//! The context serves a scripted preedit through `preedit_string`, records what the widget
//! sends back (`set_surrounding_with_selection`) and lets the check driver emit
//! `preedit-start`, `preedit-changed`, `preedit-end`, `commit`, `retrieve-surrounding`
//! and `delete-surrounding`. Nothing here talks to IBus or any real engine: a result obtained
//! through this context is evidence about the widget's signal handling only (spec NFR-05).

use std::cell::RefCell;

use gtk::glib;
use gtk::pango;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ScriptedImContext {
        pub preedit: RefCell<(String, Option<pango::AttrList>, i32)>,
        pub surrounding: RefCell<Option<(String, i32, i32)>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ScriptedImContext {
        const NAME: &'static str = "StesuraProbeScriptedImContext";
        type Type = super::ScriptedImContext;
        type ParentType = gtk::IMContext;
    }

    impl ObjectImpl for ScriptedImContext {}

    impl IMContextImpl for ScriptedImContext {
        fn preedit_string(&self) -> (glib::GString, pango::AttrList, i32) {
            let (text, attrs, cursor) = self.preedit.borrow().clone();
            (text.into(), attrs.unwrap_or_default(), cursor)
        }

        fn set_surrounding_with_selection(&self, text: &str, cursor: i32, anchor: i32) {
            self.surrounding
                .replace(Some((text.to_owned(), cursor, anchor)));
        }
    }
}

glib::wrapper! {
    /// Input-method context driven by the check code instead of an engine.
    pub struct ScriptedImContext(ObjectSubclass<imp::ScriptedImContext>) @extends gtk::IMContext;
}

impl ScriptedImContext {
    pub fn new() -> Self {
        glib::Object::new()
    }

    /// Scripts `text` as the composition and emits `preedit-changed`.
    pub fn change_preedit(&self, text: &str, attrs: Option<pango::AttrList>) {
        let cursor = i32::try_from(text.chars().count()).expect("fixture preedit is short");
        self.imp().preedit.replace((text.to_owned(), attrs, cursor));
        self.emit_by_name::<()>("preedit-changed", &[]);
    }

    /// Emits `preedit-end`.
    pub fn end(&self) {
        self.emit_by_name::<()>("preedit-end", &[]);
    }

    /// Emits `commit` with `text`.
    pub fn commit(&self, text: &str) {
        self.emit_by_name::<()>("commit", &[&text]);
    }

    /// Emits `retrieve-surrounding`; the widget's answer is read with [`Self::surrounding`].
    /// Returns whether a handler reported the request as served.
    pub fn retrieve_surrounding(&self) -> bool {
        self.imp().surrounding.replace(None);
        self.emit_by_name::<bool>("retrieve-surrounding", &[])
    }

    /// Emits `delete-surrounding` with GTK's character offset and count.
    pub fn delete_surrounding(&self, offset: i32, n_chars: i32) -> bool {
        self.emit_by_name::<bool>("delete-surrounding", &[&offset, &n_chars])
    }

    /// Text, cursor byte and anchor byte the widget last supplied.
    pub fn surrounding(&self) -> Option<(String, i32, i32)> {
        self.imp().surrounding.borrow().clone()
    }
}

impl Default for ScriptedImContext {
    fn default() -> Self {
        Self::new()
    }
}
