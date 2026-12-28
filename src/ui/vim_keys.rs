//! Vim keys on the page (EDT-09; bible 6.10, mockups 38, 39, 46 and 47): the part of the
//! module that has the keyboard, the text and the caret. An optional module, off by
//! default, whose switch belongs to this computer.
//!
//! What a key means is decided by [`Vim`] in the core, which only reads the text and
//! answers with commands. This module gives it the keys of the page, before the text and
//! after the input method, and carries the commands out: moves and selections on the
//! buffer, edits as the author would type them, copies through the clipboard of the
//! page, Undo and Find with the actions of the window. So a command is a step of Undo
//! like any other, and formatting goes with the words.
//!
//! The mode is always on screen, and Esc goes back to Normal from anywhere (NAT-02).

mod keys;
mod shortcuts;

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::pgettext;
use gtk::glib;
use stesura_core::editing_session::Pasting;
use stesura_core::key_order::Stage;
use stesura_core::vim::{Answer, Command, Key, Mode, PastePlace, Text, Vim};

use self::keys::{is_for_the_window, key_of};
use super::feature_modules::ModuleUi;
use super::hosts::aid_host::{AidContext, WritingAid};
use super::hosts::{BookHosts, HostError, HostItem, Owner};
use super::page_area::PageArea;
use super::page_keys::{KeyPlace, KeyPress};

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "vim-keys";
const OWNER: Owner = Owner::Feature(FEATURE_ID);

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
        keys: shortcuts::groups,
    };
    hosts.register("aid", HostItem::Aid(aid))
}

/// The text of the page as [`Vim`] reads it. It is built when a key asks for it and
/// kept until the text changes.
struct Reading {
    characters: Vec<char>,
    chapters: Vec<usize>,
}

/// The Vim keys of one open book.
struct VimKeys {
    context: AidContext,
    vim: RefCell<Vim>,
    reading: RefCell<Option<Rc<Reading>>>,
    /// The horizontal place that the moves by line keep.
    column: Cell<Option<f64>>,
    /// The caret and the other end of the selection as these keys left them. Anything
    /// else that is there was put by the pointer, by a command or by Find.
    placed: Cell<(i32, i32)>,
    /// The caret moved while the text did not have the keyboard: the selection is a hit
    /// of Find and not one of the author.
    moved_from_outside: Cell<bool>,
    /// A command is running: what changes is the work of these keys.
    is_running: Cell<bool>,
    follow_queued: Cell<bool>,
    shown: Cell<Option<Mode>>,
}

/// What lives while the module is on. Dropping it gives the page its keys, its caret
/// and its corner back.
struct Running {
    keys: Rc<VimKeys>,
    _place: Option<KeyPlace>,
    controllers: Vec<(gtk::Widget, gtk::EventController)>,
    handlers: Vec<(glib::Object, glib::SignalHandlerId)>,
}

impl Drop for Running {
    fn drop(&mut self) {
        for (widget, controller) in self.controllers.drain(..) {
            widget.remove_controller(&controller);
        }
        for (object, handler) in self.handlers.drain(..) {
            object.disconnect(handler);
        }
        if let Some(area) = self.keys.area() {
            area.set_block_caret(false);
        }
        (self.keys.context.show_mode)(None);
    }
}

fn start(context: &AidContext) -> Box<dyn Any> {
    let keys = Rc::new(VimKeys {
        context: context.clone(),
        vim: RefCell::new(Vim::new()),
        reading: RefCell::default(),
        column: Cell::new(None),
        placed: Cell::new((-1, -1)),
        moved_from_outside: Cell::new(false),
        is_running: Cell::new(false),
        follow_queued: Cell::new(false),
        shown: Cell::new(None),
    });
    let area = context.text.area.upgrade();
    let place = area.as_ref().map(|area| {
        let keys = keys.clone();
        area.keys()
            .add(Stage::Vim, move |press| keys.takes(press), || {})
    });
    let mut running = Running {
        keys: keys.clone(),
        _place: place,
        controllers: Vec::new(),
        handlers: Vec::new(),
    };
    if let Some(area) = area {
        running.take_window_keys(context, &area);
        running.watch(&context.text.buffer, &area);
    }
    keys.show_mode();
    keys.queue_follow();
    Box::new(running)
}

impl Running {
    /// The shortcuts of the application come before the page. Of the keys with Ctrl,
    /// those Vim has are taken before them while the text has the keyboard; Ctrl+U is
    /// Underline too, and goes on meaning that in Insert mode.
    fn take_window_keys(&mut self, context: &AidContext, area: &PageArea) {
        let first = gtk::EventControllerKey::new();
        first.set_propagation_phase(gtk::PropagationPhase::Capture);
        let (keys, weak) = (Rc::downgrade(&self.keys), area.downgrade());
        first.connect_key_pressed(move |_, key, _, held| {
            let (Some(keys), Some(area)) = (keys.upgrade(), weak.upgrade()) else {
                return glib::Propagation::Proceed;
            };
            let press = KeyPress { key, held };
            let is_ours = is_for_the_window(&press)
                && keys.mode() != Mode::Insert
                && area.surface().text().is_focus();
            if is_ours && area.keys().offer(&press, area.is_composing()) {
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        context.window.add_controller(first.clone());
        self.controllers
            .push((context.window.clone().upcast(), first.upcast()));
    }

    /// Follows what else changes the text, the caret and the clipboard.
    fn watch(&mut self, buffer: &gtk::TextBuffer, area: &PageArea) {
        let weak = Rc::downgrade(&self.keys);
        let changed = buffer.connect_changed(move |_| {
            if let Some(keys) = weak.upgrade() {
                keys.reading.replace(None);
            }
        });
        let weak = Rc::downgrade(&self.keys);
        let moved = buffer.connect_mark_set(move |buffer, _, mark| {
            let is_caret = *mark == buffer.get_insert() || *mark == buffer.selection_bound();
            if let Some(keys) = weak.upgrade().filter(|_| is_caret) {
                keys.note_move();
            }
        });
        let weak = Rc::downgrade(&self.keys);
        let clipboard = area.clipboard();
        let copied = clipboard.connect_changed(move |_| {
            // A copy of these keys is told apart by the command that is running.
            let keys = weak.upgrade().filter(|keys| !keys.is_running.get());
            if let Some(keys) = keys {
                keys.vim.borrow_mut().copied_elsewhere();
            }
        });
        self.handlers = vec![
            (buffer.clone().upcast(), changed),
            (buffer.clone().upcast(), moved),
            (clipboard.upcast(), copied),
        ];
        // Back from Find, a dialog or a pane, the caret may be somewhere else.
        let focus = gtk::EventControllerFocus::new();
        let weak = Rc::downgrade(&self.keys);
        focus.connect_enter(move |_| {
            if let Some(keys) = weak.upgrade() {
                keys.queue_follow();
            }
        });
        area.add_controller(focus.clone());
        self.controllers
            .push((area.clone().upcast(), focus.upcast()));
    }
}

impl VimKeys {
    fn area(&self) -> Option<PageArea> {
        self.context.text.area.upgrade()
    }

    fn buffer(&self) -> &gtk::TextBuffer {
        &self.context.text.buffer
    }

    fn mode(&self) -> Mode {
        self.vim.borrow().mode()
    }

    /// Whether the text itself has the keyboard, and not a mark in it or a popover.
    fn has_keyboard(&self) -> bool {
        self.area()
            .is_some_and(|area| area.surface().text().is_focus())
    }

    fn reading(&self) -> Rc<Reading> {
        if let Some(reading) = self.reading.borrow().as_ref() {
            return reading.clone();
        }
        let (start, end) = self.buffer().bounds();
        let reading = Rc::new(Reading {
            // With the marks that stand in the text: they are characters of it too.
            characters: self.buffer().slice(&start, &end, true).chars().collect(),
            chapters: self.context.commands.chapter_starts(),
        });
        self.reading.replace(Some(reading.clone()));
        reading
    }

    /// Asks the core with the text of now. No borrow is left when it answers.
    fn ask<T>(&self, question: impl FnOnce(&mut Vim, Text<'_>) -> T) -> T {
        let reading = self.reading();
        let text = Text::new(
            &reading.characters,
            &reading.chapters,
            &self.context.text.language,
        );
        question(&mut self.vim.borrow_mut(), text)
    }

    /// Handles `press`; `false` when it is not a key of Vim and goes on.
    fn takes(&self, press: &KeyPress) -> bool {
        let Some(key) = key_of(press) else {
            return false;
        };
        // While the author writes only Esc is a command: no letter waits for the text.
        if self.mode() == Mode::Insert && key != Key::Escape {
            return false;
        }
        self.follow();
        let caret = offset(self.buffer().cursor_position());
        let answer = self.ask(|vim, text| vim.press(key, text, caret));
        match answer {
            Answer::PassOn => false,
            Answer::Taken(commands) => {
                self.run(commands);
                true
            }
        }
    }

    // --- What others do ---------------------------------------------------------

    /// The caret or the selection moved.
    fn note_move(self: &Rc<Self>) {
        if self.is_running.get() {
            return;
        }
        // Find selects its hit once more as it hands the keyboard back to the text, so
        // only what follows the caret takes this back.
        if !self.has_keyboard() {
            self.moved_from_outside.set(true);
        }
        self.queue_follow();
    }

    /// Follows on an idle: the pointer moves the two ends of a selection one by one.
    fn queue_follow(self: &Rc<Self>) {
        if self.follow_queued.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let Some(keys) = weak.upgrade() else {
                return;
            };
            keys.follow_queued.set(false);
            // Find has the keyboard: the selection is still its own.
            if keys.has_keyboard() {
                keys.follow();
            }
        });
    }

    /// Takes a caret or a selection that something else placed: a selection of the
    /// author is Visual mode, a hit of Find is the place where the caret goes.
    fn follow(&self) {
        let is_hit = self.moved_from_outside.replace(false);
        let now = self.ends();
        if now == self.placed.get() || self.mode() == Mode::Insert {
            return;
        }
        let (start, end) = (offset(now.0.min(now.1)), offset(now.0.max(now.1)));
        self.column.set(None);
        let commands = self.ask(|vim, text| {
            if is_hit {
                vim.moved(text, start)
            } else {
                vim.pointed(text, start..end)
            }
        });
        self.run(commands);
    }

    /// The caret and the other end of the selection.
    fn ends(&self) -> (i32, i32) {
        let buffer = self.buffer();
        let bound = buffer.iter_at_mark(&buffer.selection_bound());
        (buffer.cursor_position(), bound.offset())
    }

    // --- Commands ---------------------------------------------------------------

    fn run(&self, commands: Vec<Command>) {
        let was_running = self.is_running.replace(true);
        let has_work = !commands.is_empty();
        let mut commands = commands.into_iter().peekable();
        while let Some(command) = commands.next() {
            // What is deleted is copied first; the two together are a cut.
            let is_cut = matches!(
                (&command, commands.peek()),
                (Command::Copy(copied), Some(Command::Delete(deleted))) if copied == deleted
            );
            if is_cut {
                commands.next();
            }
            self.carry_out(command, is_cut);
        }
        self.placed.set(self.ends());
        if has_work {
            if let Some(area) = self.area() {
                area.surface().reveal_caret();
            }
        }
        self.show_mode();
        self.is_running.set(was_running);
    }

    fn carry_out(&self, command: Command, is_cut: bool) {
        // Only the moves by line keep the column.
        let keeps_column = matches!(
            command,
            Command::ScreenLines { .. } | Command::HalfPages { .. }
        );
        if !keeps_column {
            self.column.set(None);
        }
        match command {
            Command::Caret(at) => self.buffer().place_cursor(&self.iter(at)),
            Command::Select { range, backwards } => self.select(&range, backwards),
            Command::ScreenLines { from, by } => self.step(from, by),
            Command::HalfPages { from, by } => {
                let lines = self.area().map_or(1, |area| area.surface().window_lines());
                let half = isize::try_from((lines / 2).max(1)).unwrap_or(1);
                self.step(from, by.saturating_mul(half));
            }
            Command::Copy(range) => self.copy(&range, is_cut),
            Command::Delete(range) => self.delete(&range),
            Command::NewLine(at) => {
                self.type_line_break(at);
            }
            Command::Paste { at, place, times } => self.paste(at, place, times),
            Command::Undo(times) => self.step_back("win.undo", times),
            Command::Redo(times) => self.step_back("win.redo", times),
            Command::Find => self.activate("win.find", 1),
            Command::FindAgain { back, times } => {
                let action = if back {
                    "win.find-previous"
                } else {
                    "win.find-next"
                };
                self.activate(action, times);
                self.go_to(self.ends().0.min(self.ends().1));
            }
        }
    }

    fn iter(&self, at: usize) -> gtk::TextIter {
        self.buffer()
            .iter_at_offset(i32::try_from(at).unwrap_or(i32::MAX))
    }

    fn select(&self, range: &Range<usize>, backwards: bool) {
        let (start, end) = (self.iter(range.start), self.iter(range.end));
        if backwards {
            self.buffer().select_range(&start, &end);
        } else {
            self.buffer().select_range(&end, &start);
        }
    }

    /// Goes to the buffer offset `at`, or selects up to there in a visual mode.
    fn go_to(&self, at: i32) {
        let commands = self.ask(|vim, text| vim.moved(text, offset(at)));
        for command in commands {
            match command {
                Command::Caret(at) => self.buffer().place_cursor(&self.iter(at)),
                Command::Select { range, backwards } => self.select(&range, backwards),
                _ => debug_assert!(false, "a move only places the caret"),
            }
        }
    }

    fn step(&self, from: usize, by: isize) {
        let Some(area) = self.area() else {
            return;
        };
        let from = i32::try_from(from).unwrap_or(i32::MAX);
        let by = i32::try_from(by).unwrap_or(if by < 0 { i32::MIN } else { i32::MAX });
        let (at, column) = area.surface().step_lines(from, by, self.column.get());
        self.go_to(at);
        self.column.set(Some(column));
    }

    /// Copies `range`, and cuts it with `is_cut`, as the commands of the menu do.
    fn copy(&self, range: &Range<usize>, is_cut: bool) {
        self.select(range, false);
        if (self.context.text.copy)(is_cut) {
            return;
        }
        // Content that this build only keeps has no passage: its plain text is copied.
        if let Some(area) = self.area() {
            let (start, end) = (self.iter(range.start), self.iter(range.end));
            area.clipboard()
                .set_text(&self.buffer().text(&start, &end, false));
        }
        if is_cut {
            self.delete(range);
        }
    }

    fn delete(&self, range: &Range<usize>) {
        let (mut start, mut end) = (self.iter(range.start), self.iter(range.end));
        self.buffer().begin_user_action();
        self.buffer().delete_interactive(&mut start, &mut end, true);
        self.buffer().end_user_action();
    }

    /// Starts a new line at `at`, as Enter does.
    fn type_line_break(&self, at: usize) {
        self.buffer().begin_user_action();
        self.buffer()
            .insert_interactive(&mut self.iter(at), "\n", true);
        self.buffer().end_user_action();
    }

    /// Pastes what is on the clipboard, `times` times, once it can be read.
    fn paste(&self, at: usize, place: PastePlace, times: usize) {
        let Some(area) = self.area() else {
            return;
        };
        let text = self.context.text.clone();
        let buffer = self.buffer().clone();
        let weak = area.downgrade();
        let at = i32::try_from(at).unwrap_or(i32::MAX);
        area.clipboard()
            .read_text_async(gtk::gio::Cancellable::NONE, move |read| {
                let clipboard = match read {
                    Ok(Some(clipboard)) => clipboard,
                    Ok(None) => return,
                    Err(error) => return (text.paste)(Err(error)),
                };
                buffer.place_cursor(&buffer.iter_at_offset(at));
                (text.paste_as)(&clipboard, Pasting { place, times });
                place_after_paste(&buffer, at, place);
                if let Some(area) = weak.upgrade() {
                    area.surface().reveal_caret();
                }
            });
    }

    /// Undo or Redo, `times` times. They leave the caret where the change was, which can
    /// be the end of a line.
    fn step_back(&self, action: &str, times: usize) {
        self.activate(action, times);
        self.go_to(self.buffer().cursor_position());
    }

    fn activate(&self, action: &str, times: usize) {
        for _ in 0..times {
            if WidgetExt::activate_action(&self.context.window, action, None).is_err() {
                return;
            }
        }
    }

    /// Shows the mode, when it is another one, and the caret it has.
    fn show_mode(&self) {
        let mode = self.mode();
        if self.shown.replace(Some(mode)) == Some(mode) {
            return;
        }
        if let Some(area) = self.area() {
            area.set_block_caret(mode != Mode::Insert);
        }
        (self.context.show_mode)(Some(&name_of(mode)));
    }
}

/// Leaves the caret on what was pasted at `at`: on its last character inside a line, on
/// its first where it has lines of its own.
fn place_after_paste(buffer: &gtk::TextBuffer, at: i32, place: PastePlace) {
    let mut caret = buffer.iter_at_mark(&buffer.get_insert());
    match place {
        PastePlace::Below => caret.set_offset(at + 1),
        PastePlace::Above => caret.set_offset(at),
        PastePlace::Inline if caret.offset() > at => {
            caret.backward_cursor_position();
        }
        PastePlace::Inline => {}
    }
    buffer.place_cursor(&caret);
}

/// The name of a mode in the corner. Selecting letters and selecting lines are one mode
/// to the author: the page shows which it is.
fn name_of(mode: Mode) -> String {
    match mode {
        Mode::Normal => pgettext("vim mode", "Normal"),
        Mode::Insert => pgettext("vim mode", "Insert"),
        Mode::Visual | Mode::VisualLine => pgettext("vim mode", "Visual"),
    }
}

fn offset(at: i32) -> usize {
    usize::try_from(at).unwrap_or(0)
}
