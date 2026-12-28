//! Focus Mode and typewriter scrolling (EDT-08; bible 4.4, mockups 04, 12 and 22). An
//! optional module, off by default.
//!
//! The module offers two entries to the main menu and one writing aid, which says to
//! the page area which part of the text is active and whether to hold the line of the
//! caret. How a page is dimmed and scrolled belongs to the surfaces. The author's
//! choices are settings of this computer, so the rows in Preferences and the entries
//! of the menu change the same thing.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use stesura_core::page_look::{FocusUnit, PageLook};
use stesura_core::sentence::sentence_at;

use super::accelerators::SHORTCUTS;
use super::error_text;
use super::feature_modules::ModuleUi;
use super::hosts::aid_host::{AidContext, WritingAid};
use super::hosts::menu_host::{table_entry, MenuEntry};
use super::hosts::{BookHosts, HostError, HostItem, Owner};
use super::look;

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "focus-mode";
const OWNER: Owner = Owner::Feature(FEATURE_ID);

/// A switch of the module: the name of its action, and how it reads and changes the
/// settings.
type Switch = (&'static str, fn(&PageLook) -> bool, fn(&mut PageLook));

const SWITCHES: [Switch; 2] = [
    (
        "focus-mode",
        |look| look.focus_mode,
        |look| look.focus_mode = !look.focus_mode,
    ),
    (
        "typewriter-scrolling",
        |look| look.typewriter_scrolling,
        |look| look.typewriter_scrolling = !look.typewriter_scrolling,
    ),
];

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

fn install(hosts: &BookHosts) -> Result<(), HostError> {
    hosts.register(
        "aid",
        HostItem::Aid(WritingAid {
            id: FEATURE_ID,
            owner: OWNER,
            start,
            keys: Vec::new,
        }),
    )?;
    let entries = [("win.focus-mode", 100), ("win.typewriter-scrolling", 110)];
    for (action, order) in entries {
        let entry = MenuEntry {
            owner: OWNER,
            ..table_entry(SHORTCUTS, action, order, false)
        };
        hosts.register("main-menu.view", HostItem::Menu(entry))?;
    }
    Ok(())
}

/// The module on one open book.
struct Focus {
    context: AidContext,
    actions: Vec<gio::SimpleAction>,
    /// The handlers on the buffer, which outlives the module.
    handlers: RefCell<Vec<glib::SignalHandlerId>>,
    /// The text changed since the last update: the unit follows it at once.
    is_edited: Cell<bool>,
    update: RefCell<Option<glib::SourceId>>,
}

fn start(context: &AidContext) -> Box<dyn Any> {
    let actions = SWITCHES.map(|switch| action(context, switch));
    let focus = Rc::new(Focus {
        context: context.clone(),
        actions: actions.into(),
        handlers: RefCell::default(),
        is_edited: Cell::new(false),
        update: RefCell::default(),
    });
    let buffer = &context.text.buffer;
    let weak = Rc::downgrade(&focus);
    let edited = buffer.connect_changed(move |_| {
        if let Some(focus) = weak.upgrade() {
            focus.is_edited.set(true);
            focus.queue_update();
        }
    });
    let weak = Rc::downgrade(&focus);
    let moved = buffer.connect_cursor_position_notify(move |_| {
        if let Some(focus) = weak.upgrade() {
            focus.queue_update();
        }
    });
    focus.handlers.replace(vec![edited, moved]);
    // The listener lives as long as the page, and does nothing once the module is off.
    let weak = Rc::downgrade(&focus);
    if let Some(area) = context.text.area.upgrade() {
        look::connect_changed(&area, move |_| {
            if let Some(focus) = weak.upgrade() {
                focus.follow_look();
            }
        });
    }
    focus.follow_look();
    Box::new(focus)
}

/// The action of `switch`, on the window of `context`. Its state is the setting.
fn action(context: &AidContext, (name, is_on, flip): Switch) -> gio::SimpleAction {
    let state = is_on(&look::current().device).to_variant();
    let action = gio::SimpleAction::new_stateful(name, None, &state);
    let (looks, show_toast) = (context.looks.clone(), Rc::clone(&context.show_toast));
    action.connect_activate(move |_, _| {
        if let Err(error) = looks.change_device(flip) {
            let toast = adw::Toast::builder()
                .title(error_text::message(&error))
                .use_markup(false)
                .build();
            show_toast(&toast);
        }
    });
    context.window.add_action(&action);
    action
}

impl Focus {
    /// Takes the settings in use.
    fn follow_look(&self) {
        let look = look::current().device;
        for (action, (_, is_on, _)) in self.actions.iter().zip(SWITCHES) {
            action.set_state(&is_on(&look).to_variant());
        }
        if let Some(area) = self.context.text.area.upgrade() {
            area.hold_line(look.typewriter_scrolling);
        }
        self.update();
    }

    /// Asks for an update before the next frame. An edit changes the text in steps
    /// and moves the caret more than once: only where it ends counts.
    fn queue_update(self: &Rc<Self>) {
        if self.update.borrow().is_some() {
            return;
        }
        let weak = Rc::downgrade(self);
        let source = glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
            if let Some(focus) = weak.upgrade() {
                focus.update.replace(None);
                focus.update();
            }
            glib::ControlFlow::Break
        });
        self.update.replace(Some(source));
    }

    /// Tells the page which part of the text is active now.
    fn update(&self) {
        let look = look::current().device;
        let unit = look.focus_mode.then(|| self.unit(look.focus_unit));
        let fades = !self.is_edited.take();
        if let Some(area) = self.context.text.area.upgrade() {
            area.focus_on(unit, fades);
        }
    }

    /// The characters of the paragraph or the sentence of the caret.
    fn unit(&self, unit: FocusUnit) -> Range<i32> {
        let buffer = &self.context.text.buffer;
        let caret = buffer.iter_at_mark(&buffer.get_insert());
        let (mut start, mut end) = (caret, caret);
        start.set_line_offset(0);
        if !end.ends_line() {
            end.forward_to_line_end();
        }
        match unit {
            FocusUnit::Paragraph => start.offset()..end.offset(),
            FocusUnit::Sentence => {
                // A slice has one character for each place, also for a widget.
                let paragraph = buffer.slice(&start, &end, true);
                let at = usize::try_from(caret.line_offset()).unwrap_or(0);
                let sentence = sentence_at(&paragraph, at, &self.context.text.language);
                // The space before the next sentence is left out, or the edge of its
                // first letter would be in ink; the caret never is.
                let written = paragraph.chars().take(sentence.end).collect::<Vec<_>>();
                let spaces = written.iter().rev().take_while(|c| c.is_whitespace());
                let end = (sentence.end - spaces.count()).max(at).max(sentence.start);
                let place = |at: usize| start.offset() + i32::try_from(at).unwrap_or(0);
                place(sentence.start)..place(end)
            }
        }
    }
}

/// Puts the page and the window back as they are without the module.
impl Drop for Focus {
    fn drop(&mut self) {
        for handler in self.handlers.take() {
            self.context.text.buffer.disconnect(handler);
        }
        if let Some(update) = self.update.take() {
            update.remove();
        }
        if let Some(area) = self.context.text.area.upgrade() {
            area.focus_on(None, false);
            area.hold_line(false);
        }
        for action in &self.actions {
            self.context.window.remove_action(&action.name());
        }
    }
}
