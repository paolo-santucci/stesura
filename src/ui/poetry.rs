//! Poetry: the commands that make a paragraph verse and begin a new one (EDT-03, OPT-01).
//! An optional module.
//!
//! The module offers the look and its entry in the Format menu. The command writes the
//! book, so it stays with the other formatting commands, and the page shows the verse
//! of a book whether or not this is on. Body Paragraph turns verse back into prose.
//!
//! Ctrl+Shift+Enter makes room for verse at the caret. A stanza has no empty line, so
//! until the author writes there the new line is an empty paragraph, and its first letter
//! makes it verse, in italics. Pressed at the end of a line of verse, the new line goes
//! on with the same stanza.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib};
use stesura_core::editing_session::EditingSession;
use stesura_core::manuscript::BlockKind;

use super::accelerators::SHORTCUTS;
use super::before_input;
use super::book_commands::BookCommands;
use super::edit_actions::EditAction;
use super::feature_modules::ModuleUi;
use super::hosts::aid_host::{AidContext, WritingAid};
use super::hosts::menu_host::{table_entry, MenuEntry};
use super::hosts::{BookHosts, Books, HostError, HostItem, Owner};
use super::look_face::LookItem;

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "poetry";
const OWNER: Owner = Owner::Feature(FEATURE_ID);

/// The place of the entry among those of the shell, which keep their number in the
/// table: after Flush Paragraph and before Body Paragraph.
const MENU_ORDER: u32 = 50;

/// The action of Ctrl+Shift+Enter.
const NEW_PARAGRAPH: &str = "poetry-paragraph";

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

fn install(hosts: &BookHosts) -> Result<(), HostError> {
    let look = LookItem {
        id: FEATURE_ID,
        owner: OWNER,
        order: 0,
        action: EditAction::Poetry,
    };
    hosts.register("look", HostItem::Look(look))?;
    let entry = MenuEntry {
        owner: OWNER,
        books: Books::Prose,
        ..table_entry(SHORTCUTS, "win.poetry", MENU_ORDER, false)
    };
    hosts.register("main-menu.format", HostItem::Menu(entry))?;
    let aid = WritingAid {
        id: FEATURE_ID,
        owner: OWNER,
        start,
        keys: Vec::new,
    };
    hosts.register("aid", HostItem::Aid(aid))
}

/// Ctrl+Shift+Enter on one open book.
struct NewVerse {
    context: AidContext,
    commands: BookCommands,
    action: gio::SimpleAction,
    /// The handlers on the buffer, which outlives the module.
    handlers: RefCell<Vec<glib::SignalHandlerId>>,
    waiting: RefCell<Option<Waiting>>,
}

/// An empty paragraph where verse is about to begin.
struct Waiting {
    /// Where it starts.
    start: gtk::TextMark,
    /// The characters of the book while it is empty. Any more are what is written in it.
    size: i32,
    /// It goes on with the stanza before it.
    joins: bool,
}

fn start(context: &AidContext) -> Box<dyn Any> {
    let action = gio::SimpleAction::new(NEW_PARAGRAPH, None);
    context.window.add_action(&action);
    let verse = Rc::new(NewVerse {
        context: context.clone(),
        commands: context.commands.clone(),
        action: action.clone(),
        handlers: RefCell::default(),
        waiting: RefCell::default(),
    });
    let weak = Rc::downgrade(&verse);
    action.connect_activate(move |_, _| {
        if let Some(verse) = weak.upgrade() {
            verse.make_room();
        }
    });
    let follow = || {
        let weak = Rc::downgrade(&verse);
        move || {
            let Some(verse) = weak.upgrade() else {
                return;
            };
            if verse.waiting.borrow().is_none() {
                return;
            }
            // The buffer still belongs to the signal.
            let weak = Rc::downgrade(&verse);
            before_input::run(move || {
                if let Some(verse) = weak.upgrade() {
                    verse.look_at_place();
                }
            });
        }
    };
    let buffer = &context.text.buffer;
    let (written, moved) = (follow(), follow());
    verse.handlers.replace(vec![
        buffer.connect_end_user_action(move |_| written()),
        buffer.connect_cursor_position_notify(move |_| moved()),
    ]);
    verse.commands.connect_refreshed(&verse, |verse| {
        verse.action.set_enabled(verse.commands.shows_manuscript());
    });
    Box::new(verse)
}

impl NewVerse {
    /// Makes an empty paragraph at the caret and waits for what is written there. In
    /// the middle of a paragraph it stands between the two parts.
    fn make_room(&self) {
        let Some((line, caret)) = self.commands.caret_line() else {
            return;
        };
        let (at_start, at_end) = (caret == line.range.start, caret == line.range.end);
        match line.kind {
            BlockKind::Paragraph(_) if line.range.is_empty() => self.wait(false),
            BlockKind::Paragraph(_) => {
                let breaks = if at_start || at_end { "\n" } else { "\n\n" };
                self.write(breaks);
                if !at_end {
                    let buffer = &self.context.text.buffer;
                    buffer.place_cursor(&buffer.iter_at_offset(buffer.cursor_position() - 1));
                }
                self.wait(false);
            }
            BlockKind::StanzaLine { .. } if at_end => {
                if self.commands.edit(EditingSession::end_stanza) {
                    self.wait(true);
                }
            }
            // The two parts of the line are verse already.
            BlockKind::StanzaLine { .. } if !at_start => self.write("\n"),
            // Before a line of verse, in a box and at a scene break there is no room.
            _ => {}
        }
    }

    fn write(&self, text: &str) {
        let buffer = &self.context.text.buffer;
        buffer.begin_user_action();
        buffer.insert_interactive_at_cursor(text, true);
        buffer.end_user_action();
    }

    /// Waits for verse in the empty paragraph of the caret.
    fn wait(&self, joins: bool) {
        self.forget();
        let buffer = &self.context.text.buffer;
        let caret = buffer.iter_at_offset(buffer.cursor_position());
        self.waiting.replace(Some(Waiting {
            start: buffer.create_mark(None, &caret, true),
            size: buffer.char_count(),
            joins,
        }));
    }

    fn forget(&self) {
        if let Some(waiting) = self.waiting.take() {
            self.context.text.buffer.delete_mark(&waiting.start);
        }
    }

    /// Makes verse of what was written in the empty paragraph. Gives it up when the
    /// caret has left it or something else has changed: it is then a paragraph like
    /// any other.
    fn look_at_place(&self) {
        let buffer = &self.context.text.buffer;
        let found = self.waiting.borrow().as_ref().map(|waiting| {
            let start = buffer.iter_at_mark(&waiting.start);
            let mut end = start;
            if !end.ends_line() {
                end.forward_to_line_end();
            }
            let written = end.offset() - start.offset();
            let caret = buffer.iter_at_offset(buffer.cursor_position());
            let is_its_own = start.starts_line()
                && caret.line() == start.line()
                && buffer.char_count() == waiting.size + written;
            (is_its_own.then_some(written), waiting.joins)
        });
        match found {
            None | Some((Some(0), _)) => {}
            Some((None, _)) => self.forget(),
            Some((Some(_), joins)) => {
                self.forget();
                self.commands
                    .edit(|session, caret| session.begin_verse(caret, joins));
            }
        }
    }
}

impl Drop for NewVerse {
    fn drop(&mut self) {
        self.forget();
        for handler in self.handlers.take() {
            self.context.text.buffer.disconnect(handler);
        }
        self.context.window.remove_action(NEW_PARAGRAPH);
    }
}
