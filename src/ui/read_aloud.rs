//! Read Aloud and Look Up (LNG-07; bible 6.10, mockups 60, 61 and 84). An optional
//! module, off by default.
//!
//! The module adds two entries to the context menu of the text: one opens the word in a
//! dictionary, the other reads from its sentence on. Reading never holds the page: the
//! author can write, scroll and choose another view meanwhile. It ends with Stop, with
//! Esc, at the end of the book, and when the module or the book goes.

mod look_up;
mod reading;
mod stop_bar;
mod voice_thread;

use std::any::Any;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gdk, gio, glib};
use stesura_core::key_order::Stage;
use stesura_core::storage::SpeechSettings;

use self::reading::{End, Reading};
use self::stop_bar::StopBar;
use super::context_word::ContextWord;
use super::error_text;
use super::feature_modules::ModuleUi;
use super::hosts::aid_host::{AidContext, WritingAid};
use super::hosts::{BookHosts, HostError, HostItem, Owner};
use super::key_caps::{KeyGroup, KeyRow};
use super::language_name::language_name;
use super::page_keys::KeyPlace;

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "read-aloud";
const OWNER: Owner = Owner::Feature(FEATURE_ID);

const LOOK_UP_ACTION: &str = "look-up";
const READ_ACTION: &str = "read-aloud";

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

fn install(hosts: &BookHosts) -> Result<(), HostError> {
    let aid = WritingAid {
        id: FEATURE_ID,
        owner: OWNER,
        start,
        keys,
    };
    hosts.register("aid", HostItem::Aid(aid))
}

fn keys() -> Vec<KeyGroup> {
    vec![KeyGroup {
        title: gettext("Reading Aloud"),
        family: gettext("Reading Aloud"),
        rows: vec![KeyRow {
            label: pgettext("reading aloud", "Stop"),
            caps: &["Esc"],
        }],
    }]
}

/// The module on one open book.
struct ReadAloud {
    context: AidContext,
    actions: [gio::SimpleAction; 2],
    /// The entries of the module in the context menu.
    entries: gio::Menu,
    opens: RefCell<Option<ContextWord>>,
    reading: RefCell<Option<Running>>,
}

/// What is there while a voice reads. Dropping it puts the page back.
struct Running {
    reading: Rc<Reading>,
    /// There once the voice is.
    _bar: Option<StopBar>,
    _escape: Option<KeyPlace>,
}

fn start(context: &AidContext) -> Box<dyn Any> {
    let this = Rc::new_cyclic(|weak: &Weak<ReadAloud>| {
        let action = |name, target, run: fn(&Rc<ReadAloud>, &glib::Variant)| {
            let action = gio::SimpleAction::new(name, Some(target));
            let weak = weak.clone();
            action.connect_activate(move |_, target| {
                if let (Some(this), Some(target)) = (weak.upgrade(), target) {
                    run(&this, target);
                }
            });
            context.window.add_action(&action);
            action
        };
        ReadAloud {
            context: context.clone(),
            actions: [
                action(LOOK_UP_ACTION, glib::VariantTy::STRING, |this, word| {
                    if let Some(word) = word.str() {
                        look_up::open(&this.context, word);
                    }
                }),
                action(READ_ACTION, glib::VariantTy::INT32, |this, offset| {
                    if let Some(offset) = offset.get() {
                        this.read_from(offset);
                    }
                }),
            ],
            entries: gio::Menu::new(),
            opens: RefCell::default(),
            reading: RefCell::default(),
        }
    });
    context.text.menu.append_section(None, &this.entries);
    if let Some(area) = context.text.area.upgrade() {
        let weak = Rc::downgrade(&this);
        let opens = ContextWord::connect(&area, &context.text.buffer, move |opening| {
            if let Some(this) = weak.upgrade() {
                this.fill_menu(opening.offset);
            }
        });
        this.opens.replace(Some(opens));
    }
    Box::new(this)
}

impl ReadAloud {
    /// Shows in the context menu what can be done at `offset`.
    fn fill_menu(&self, offset: Option<i32>) {
        self.entries.remove_all();
        let Some(offset) = offset else {
            return;
        };
        let item = |label: &str, action: &str, target: glib::Variant| {
            // A menu takes one underscore for the mark of a key.
            let item = gio::MenuItem::new(Some(&label.replace('_', "__")), None);
            item.set_action_and_target_value(Some(&format!("win.{action}")), Some(&target));
            self.entries.append_item(&item);
        };
        if let Some(word) = look_up::word_at(&self.context.text, offset) {
            let label = gettext("Look Up “{word}”").replace("{word}", &word);
            item(&label, LOOK_UP_ACTION, word.to_variant());
        }
        item(
            &gettext("Read Aloud From Here"),
            READ_ACTION,
            offset.to_variant(),
        );
    }

    /// Reads from the sentence at `offset` to the end of the book, in place of what is
    /// being read.
    fn read_from(self: &Rc<Self>, offset: i32) {
        self.stop();
        let device = self.context.looks.device();
        // A damaged file does not keep the author from listening.
        let settings = device.speech().unwrap_or_else(|error| {
            self.say(&error_text::message(&error));
            SpeechSettings::default()
        });
        let (begun, ended) = (Rc::downgrade(self), Rc::downgrade(self));
        let reading = Reading::start(
            &self.context.text,
            offset,
            settings,
            move || {
                if let Some(this) = begun.upgrade() {
                    this.show_stop();
                }
            },
            move |end| {
                if let Some(this) = ended.upgrade() {
                    this.stop();
                    this.explain(end);
                }
            },
        );
        self.reading.replace(Some(Running {
            reading,
            _bar: None,
            _escape: None,
        }));
    }

    /// Offers the ways to stop: the voice is there.
    fn show_stop(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let bar = StopBar::show(&self.context.desk, move || {
            if let Some(this) = weak.upgrade() {
                this.stop();
            }
        });
        let weak = Rc::downgrade(self);
        let escape = self.context.text.area.upgrade().map(|area| {
            let takes = move |press: &super::page_keys::KeyPress| {
                let is_escape = press.key == gdk::Key::Escape;
                let this = weak.upgrade().filter(|_| is_escape);
                this.as_ref().inspect(|this| this.stop()).is_some()
            };
            area.keys().add(Stage::ReadAloud, takes, || {})
        });
        if let Some(running) = self.reading.borrow_mut().as_mut() {
            running._bar = Some(bar);
            running._escape = escape;
        }
    }

    fn stop(&self) {
        // The borrow ends before the page is put back.
        let ended = self.reading.take();
        if let Some(ended) = ended {
            ended.reading.end();
        }
    }

    /// Tells the author why nothing is read, where they did not ask for it.
    fn explain(&self, end: End) {
        match end {
            End::Done => {}
            End::NoVoice => {
                let language = language_name(&self.context.text.language);
                let message = gettext("No voice for {language} on this computer");
                self.say(&message.replace("{language}", &language));
            }
            End::Failed(error) => {
                glib::g_warning!("stesura", "reading aloud: {error}");
                self.say(&gettext("The voice stopped answering"));
            }
        }
    }

    fn say(&self, message: &str) {
        let toast = adw::Toast::builder()
            .title(message)
            .use_markup(false)
            .build();
        (self.context.show_toast)(&toast);
    }
}

impl Drop for ReadAloud {
    fn drop(&mut self) {
        if let Some(running) = self.reading.take() {
            running.reading.end();
            running.reading.wait_for_silence();
        }
        for action in &self.actions {
            self.context.window.remove_action(&action.name());
        }
        let menu = &self.context.text.menu;
        let own = self.entries.upcast_ref::<gio::MenuModel>();
        // Other sections can have come and gone since this one was added.
        let place = (0..menu.n_items())
            .find(|place| menu.item_link(*place, "section").as_ref() == Some(own));
        if let Some(place) = place {
            menu.remove(place);
        }
    }
}
