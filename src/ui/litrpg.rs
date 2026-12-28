//! LitRPG boxes (EDT-10; bible 6.10, mockups 36 and 37): the keys and the command that
//! write one. An optional module, off by default.
//!
//! The page shows the boxes of a book whether or not this is on, and their text can be
//! written like any other. The module adds what makes and leaves a box: `[[` at the
//! start of a line, Enter on the blank last line, Backspace at the start, and the entry
//! of the Format menu. Each is one step of Undo of the session.

use std::any::Any;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gdk, gio};
use stesura_core::editing_session::{BlockLook, EditingSession};
use stesura_core::key_order::Stage;

use super::book_commands::BookCommands;
use super::enter_controller::is_enter_press;
use super::feature_modules::ModuleUi;
use super::hosts::aid_host::{AidContext, WritingAid};
use super::hosts::menu_host::MenuEntry;
use super::hosts::{BookHosts, Books, HostError, HostItem, Owner};
use super::page_keys::{KeyPlace, KeyPress};
use super::typed_character::TypedCharacter;

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "litrpg";
const OWNER: Owner = Owner::Feature(FEATURE_ID);

const ACTION: &str = "litrpg-box";
/// The place of the entry in the Format menu, after Poetry and before Body Paragraph.
const MENU_ORDER: u32 = 55;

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
        keys: Vec::new,
    };
    hosts.register("aid", HostItem::Aid(aid))?;
    let entry = MenuEntry {
        id: "win.litrpg-box",
        owner: OWNER,
        order: MENU_ORDER,
        label: || gettext("LitRPG Box"),
        action: "win.litrpg-box",
        target: None,
        accelerator: None,
        hide_when_disabled: false,
        books: Books::Prose,
    };
    hosts.register("main-menu.format", HostItem::Menu(entry))
}

/// The module on one open book.
struct Boxes {
    commands: BookCommands,
    window: adw::ApplicationWindow,
    /// Checked while the caret is in a box.
    action: gio::SimpleAction,
}

fn start(context: &AidContext) -> Box<dyn Any> {
    let commands = context.commands.clone();
    let action = gio::SimpleAction::new_stateful(ACTION, None, &false.to_variant());
    let run = commands.clone();
    action.connect_activate(move |_, _| {
        run.set_look(if run.is_in_box() {
            BlockLook::Body
        } else {
            BlockLook::Litrpg
        });
    });
    context.window.add_action(&action);
    let boxes = Rc::new(Boxes {
        commands: commands.clone(),
        window: context.window.clone(),
        action,
    });
    boxes.follow();
    commands.connect_refreshed(&boxes, Boxes::follow);
    let typed: Option<TypedCharacter> = commands.connect_typed(
        |previous, character| character == '[' && previous == Some('['),
        |commands| {
            commands.edit(EditingSession::open_box);
        },
    );
    let keys: Option<KeyPlace> = context.text.area.upgrade().map(|area| {
        let buffer = context.text.buffer.clone();
        let takes = move |press: &KeyPress| takes(&commands, &buffer, press);
        area.keys().add(Stage::Block, takes, || {})
    });
    Box::new((boxes, typed, keys))
}

/// Enter on the blank last line of a box leaves it, and Backspace at its start gives
/// its first line back to the prose. Anywhere else both are typing.
fn takes(commands: &BookCommands, buffer: &gtk::TextBuffer, press: &KeyPress) -> bool {
    let caret = buffer.iter_at_offset(buffer.cursor_position());
    // The session looks through the chapter: only where a box can answer.
    if buffer.has_selection() || !caret.starts_line() {
        return false;
    }
    if is_enter_press(press.key, press.held) {
        return commands.edit(EditingSession::leave_box);
    }
    let is_backspace = press.key == gdk::Key::BackSpace && press.held.is_empty();
    is_backspace && commands.edit(EditingSession::unbox_first_line)
}

impl Boxes {
    /// Shows in the menu whether the caret is in a box.
    fn follow(&self) {
        self.action.set_enabled(self.commands.shows_manuscript());
        self.action
            .set_state(&self.commands.is_in_box().to_variant());
    }
}

impl Drop for Boxes {
    fn drop(&mut self) {
        self.window.remove_action(ACTION);
    }
}
