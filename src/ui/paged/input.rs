//! The keyboard of the pages: which key does what, and doing it (FR-28, KEY-05).
//!
//! The keys are those of GTK's own text view, so that the pages and the continuous
//! view answer to the same ones. Every edit is a user action on the shared buffer:
//! the edit bridge hears it there and the session records it, as it does for the
//! continuous view.

use gtk::gdk::{Key, ModifierType};
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gio, glib};

use super::book::LineStep;
use super::chapter::Spot;
use super::view::{imp, PagedView};

/// The way of a movement or a deletion in the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Back,
    Forward,
}

/// How far the caret goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// What the reader sees as one letter.
    Letter(Way),
    Word(Way),
    /// To the start or the end of the paragraph, then of the next.
    Paragraph(Way),
    Line(Way),
    /// To the start or the end of the line.
    LineEdge(Way),
    Page(Way),
    /// To the start or the end of the book.
    Book(Way),
}

/// What a key asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Move {
        step: Step,
        /// The selection follows the caret.
        extend: bool,
    },
    Delete(Step),
    NewLine,
    SelectAll,
    Unselect,
    Cut,
    Copy,
    Paste,
    Emoji,
    Menu,
}

/// The command of a key, or `None` when it is not one of the text's.
pub(super) fn command(key: Key, state: ModifierType) -> Option<Command> {
    let held = state
        & (ModifierType::SHIFT_MASK
            | ModifierType::CONTROL_MASK
            | ModifierType::ALT_MASK
            | ModifierType::SUPER_MASK
            | ModifierType::HYPER_MASK
            | ModifierType::META_MASK);
    let shift = held.contains(ModifierType::SHIFT_MASK);
    let control = held.contains(ModifierType::CONTROL_MASK);
    if !(ModifierType::SHIFT_MASK | ModifierType::CONTROL_MASK).contains(held) {
        return None;
    }
    movement(key, control)
        .map(|step| Command::Move {
            step,
            extend: shift,
        })
        .or_else(|| edit(key, control, shift))
}

/// The movement of a key.
fn movement(key: Key, control: bool) -> Option<Step> {
    let way = match key {
        Key::Left | Key::KP_Left | Key::Up | Key::KP_Up => Way::Back,
        Key::Home | Key::KP_Home | Key::Page_Up | Key::KP_Page_Up => Way::Back,
        Key::Right | Key::KP_Right | Key::Down | Key::KP_Down => Way::Forward,
        Key::End | Key::KP_End | Key::Page_Down | Key::KP_Page_Down => Way::Forward,
        _ => return None,
    };
    Some(match (key, control) {
        (Key::Left | Key::KP_Left | Key::Right | Key::KP_Right, false) => Step::Letter(way),
        (Key::Left | Key::KP_Left | Key::Right | Key::KP_Right, true) => Step::Word(way),
        (Key::Up | Key::KP_Up | Key::Down | Key::KP_Down, false) => Step::Line(way),
        (Key::Up | Key::KP_Up | Key::Down | Key::KP_Down, true) => Step::Paragraph(way),
        (Key::Home | Key::KP_Home | Key::End | Key::KP_End, false) => Step::LineEdge(way),
        (Key::Home | Key::KP_Home | Key::End | Key::KP_End, true) => Step::Book(way),
        // With Control these are the chapters, which the window has.
        (_, false) => Step::Page(way),
        (_, true) => return None,
    })
}

/// The command of a key that does not move the caret.
fn edit(key: Key, control: bool, shift: bool) -> Option<Command> {
    let deletion = |way| match (control, shift) {
        (false, _) => Step::Letter(way),
        (true, false) => Step::Word(way),
        (true, true) => Step::Paragraph(way),
    };
    Some(match (key, control, shift) {
        (Key::BackSpace, ..) => Command::Delete(deletion(Way::Back)),
        (Key::Delete | Key::KP_Delete, false, true) => Command::Cut,
        (Key::Delete | Key::KP_Delete, ..) => Command::Delete(deletion(Way::Forward)),
        (Key::Return | Key::KP_Enter | Key::ISO_Enter, false, _) => Command::NewLine,
        (Key::a | Key::slash, true, false) => Command::SelectAll,
        (Key::A, true, true) | (Key::backslash, true, false) => Command::Unselect,
        (Key::x, true, false) => Command::Cut,
        (Key::c, true, false) => Command::Copy,
        (Key::v, true, false) => Command::Paste,
        (Key::Insert | Key::KP_Insert, true, false) => Command::Copy,
        (Key::Insert | Key::KP_Insert, false, true) => Command::Paste,
        (Key::period | Key::semicolon, true, false) => Command::Emoji,
        (Key::F10, false, true) | (Key::Menu, false, false) => Command::Menu,
        _ => return None,
    })
}

/// The names of the widget's actions, which its context menu lists.
const CUT: &str = "clipboard.cut";
const COPY: &str = "clipboard.copy";
const PASTE: &str = "clipboard.paste";
const DELETE: &str = "selection.delete";
const SELECT_ALL: &str = "selection.select-all";
const EMOJI: &str = "misc.insert-emoji";

/// Gives the class the actions of its context menu.
pub(super) fn install_actions(klass: &mut <imp::PagedView as ObjectSubclass>::Class) {
    for (name, command) in [
        (CUT, Command::Cut),
        (COPY, Command::Copy),
        (PASTE, Command::Paste),
        (DELETE, Command::Delete(Step::Letter(Way::Forward))),
        (SELECT_ALL, Command::SelectAll),
        (EMOJI, Command::Emoji),
    ] {
        klass.install_action(name, None, move |view, _, _| view.run(command));
    }
}

/// The entries every text has, and then those of the book.
fn context_menu(own: &gio::Menu) -> gio::Menu {
    use gettextrs::gettext;
    let section = |entries: &[(String, &str)]| {
        let menu = gio::Menu::new();
        for (label, action) in entries {
            menu.append(Some(label), Some(action));
        }
        menu
    };
    let menu = gio::Menu::new();
    menu.append_section(
        None,
        &section(&[
            (gettext("Cut"), CUT),
            (gettext("Copy"), COPY),
            (gettext("Paste"), PASTE),
            (gettext("Delete"), DELETE),
        ]),
    );
    menu.append_section(
        None,
        &section(&[(gettext("Undo"), "win.undo"), (gettext("Redo"), "win.redo")]),
    );
    menu.append_section(
        None,
        &section(&[
            (gettext("Select All"), SELECT_ALL),
            (gettext("Insert Emoji"), EMOJI),
        ]),
    );
    menu.append_section(None, own);
    menu
}

impl PagedView {
    pub(super) fn connect_keys(&self) {
        let keys = gtk::EventControllerKey::new();
        keys.set_im_context(self.imp().input_method.get());
        let weak = self.downgrade();
        keys.connect_key_pressed(move |_, key, _, state| {
            let command = command(key, state);
            match (weak.upgrade(), command) {
                (Some(view), Some(command)) => {
                    view.run(command);
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.add_controller(keys);
        let focus = gtk::EventControllerFocus::new();
        let weak = self.downgrade();
        focus.connect_enter(move |_| {
            if let Some(view) = weak.upgrade() {
                view.focus_changed(true);
            }
        });
        let weak = self.downgrade();
        focus.connect_leave(move |_| {
            if let Some(view) = weak.upgrade() {
                view.focus_changed(false);
            }
        });
        self.add_controller(focus);
    }

    /// Does what `command` says.
    pub(super) fn run(&self, command: Command) {
        self.finish_composing();
        let buffer = self.buffer();
        match command {
            Command::Move { step, extend } => self.move_caret(step, extend),
            Command::Delete(step) => self.delete(step),
            Command::NewLine => self.insert("\n"),
            Command::SelectAll => {
                buffer.select_range(&buffer.end_iter(), &buffer.start_iter());
            }
            Command::Unselect => {
                buffer.place_cursor(&buffer.iter_at_mark(&buffer.get_insert()));
            }
            Command::Copy if !(self.text().copy)(false) => {
                buffer.copy_clipboard(&self.clipboard());
            }
            Command::Cut if !(self.text().copy)(true) => {
                buffer.cut_clipboard(&self.clipboard(), true);
            }
            Command::Copy | Command::Cut => {}
            Command::Paste => self.paste(),
            Command::Emoji => self.choose_emoji(),
            Command::Menu => self.open_menu(None),
        }
    }

    /// Writes `text` at the caret, in place of the selection.
    pub(super) fn insert(&self, text: &str) {
        let buffer = self.buffer();
        buffer.begin_user_action();
        buffer.delete_selection(true, true);
        buffer.insert_interactive_at_cursor(text, true);
        buffer.end_user_action();
    }

    fn paste(&self) {
        let handler = self.text().paste.clone();
        let done = move |text: Result<Option<glib::GString>, glib::Error>| match text {
            Ok(Some(text)) => handler(Ok(text.to_string())),
            // An empty clipboard is not a failure; there is nothing to paste.
            Ok(None) => {}
            Err(error) => handler(Err(error)),
        };
        self.clipboard()
            .read_text_async(gio::Cancellable::NONE, done);
    }

    fn delete(&self, step: Step) {
        let buffer = self.buffer();
        buffer.begin_user_action();
        let mut from = buffer.iter_at_mark(&buffer.get_insert());
        // A selection goes whole, whatever the key.
        if !buffer.delete_selection(true, true) {
            if step == Step::Letter(Way::Back) {
                // Takes one accent at a time where the script wants it.
                buffer.backspace(&mut from, true, true);
            } else if let Some(mut to) = self.target(step, from) {
                buffer.delete_interactive(&mut from, &mut to, true);
            }
        }
        buffer.end_user_action();
    }

    /// Where `step` leads in the text, for the steps that do not depend on lines.
    fn target(&self, step: Step, from: gtk::TextIter) -> Option<gtk::TextIter> {
        let mut to = from;
        match step {
            Step::Letter(Way::Back) => to.backward_cursor_position(),
            Step::Letter(Way::Forward) => to.forward_cursor_position(),
            Step::Word(Way::Back) => {
                // Before the first word there is only the start.
                to.backward_word_start() || {
                    to.set_offset(0);
                    true
                }
            }
            Step::Word(Way::Forward) => to.forward_word_end(),
            Step::Paragraph(Way::Back) => {
                if to.starts_line() {
                    to.backward_line();
                }
                to.set_line_offset(0);
                true
            }
            Step::Paragraph(Way::Forward) => {
                if to.ends_line() {
                    to.forward_line();
                }
                to.ends_line() || to.forward_to_line_end()
            }
            Step::Book(Way::Back) => {
                to.set_offset(0);
                true
            }
            Step::Book(Way::Forward) => {
                to.forward_to_end();
                true
            }
            Step::Line(_) | Step::LineEdge(_) | Step::Page(_) => return None,
        };
        Some(to)
    }

    fn move_caret(&self, step: Step, extend: bool) {
        self.sync();
        let buffer = self.buffer();
        let caret = buffer.iter_at_mark(&buffer.get_insert());
        // An arrow without Shift leaves the selection at the end it points to.
        if let (Step::Letter(way), false, Some((start, end))) =
            (step, extend, buffer.selection_bounds())
        {
            let edge = if way == Way::Back { start } else { end };
            self.place_caret(plain(&edge), false);
            return;
        }
        if let Some(target) = self.target(step, caret) {
            self.place_caret(plain(&target), extend);
            return;
        }
        let spot = self.caret_spot();
        let (target, column) = {
            let mut pages = self.pages().borrow_mut();
            let column = self.imp().column.get();
            let column = column.or_else(|| Some(pages.place(spot)?.x)).unwrap_or(0.0);
            let target = match step {
                Step::LineEdge(Way::Back) => pages.line_of(spot).map(|(line, _)| Spot {
                    offset: line.start,
                    upstream: false,
                }),
                Step::LineEdge(Way::Forward) => pages.line_of(spot).map(|(_, end)| end),
                Step::Page(way) => pages.step(spot, LineStep::Pages(sign(way)), column),
                Step::Line(way) => pages.step(spot, LineStep::Lines(sign(way)), column),
                _ => None,
            };
            (target, column)
        };
        if let Some(target) = target {
            self.place_caret(target, extend);
        }
        if matches!(step, Step::Line(_) | Step::Page(_)) {
            self.imp().column.set(Some(column));
        }
    }

    /// The offset `by` lines away from `from`: see `PageSurface::step_lines`.
    pub(super) fn step_lines(&self, from: i32, by: i32, column: Option<f64>) -> (i32, f64) {
        self.sync();
        let mut spot = Spot {
            offset: usize::try_from(from).unwrap_or(0),
            upstream: false,
        };
        let mut pages = self.pages().borrow_mut();
        let column = column.or_else(|| Some(pages.place(spot)?.x)).unwrap_or(0.0);
        // One line at a time, up to the edge of the book: a longer step would go to its
        // very start or end.
        for _ in 0..by.unsigned_abs() {
            let line = pages.line_of(spot).map(|(line, _)| line);
            let Some(next) = pages.step(spot, LineStep::Lines(by.signum()), column) else {
                break;
            };
            if pages.line_of(next).map(|(line, _)| line) == line {
                break;
            }
            spot = next;
        }
        // The end of a line broken in a word is the start of the next one.
        let at = spot.offset - usize::from(spot.upstream && spot.offset > 0);
        (i32::try_from(at).unwrap_or(i32::MAX), column)
    }

    /// Puts the caret at `spot` and shows it. The other end of the selection stays
    /// where it is with `extend`.
    pub(super) fn place_caret(&self, spot: Spot, extend: bool) {
        self.set_caret(spot, extend);
        self.show_caret();
    }

    /// The same for a place under the pointer: it is in the window already, and
    /// typewriter scrolling must not take the text away from under the hand.
    pub(super) fn point_caret(&self, spot: Spot, extend: bool) {
        self.set_caret(spot, extend);
        self.keep_caret_in_view();
    }

    fn set_caret(&self, spot: Spot, extend: bool) {
        let buffer = self.buffer();
        let place = buffer.iter_at_offset(i32::try_from(spot.offset).unwrap_or(i32::MAX));
        if extend {
            buffer.move_mark(&buffer.get_insert(), &place);
        } else {
            buffer.place_cursor(&place);
        }
        // The buffer told of the move, which forgot these two.
        self.imp().upstream.set(spot.upstream);
        self.imp().column.set(None);
        self.announce_mark(spot.offset);
    }

    fn choose_emoji(&self) {
        let chooser = gtk::EmojiChooser::new();
        let weak = self.downgrade();
        chooser.connect_emoji_picked(move |_, emoji| {
            if let Some(view) = weak.upgrade() {
                view.insert(emoji);
            }
        });
        self.pop_up(chooser.upcast_ref(), None);
    }

    /// Opens the context menu at a point, or at the caret.
    pub(super) fn open_menu(&self, at: Option<(f64, f64)>) {
        let selected = self.buffer().has_selection();
        for action in [CUT, COPY, DELETE] {
            self.action_set_enabled(action, selected);
        }
        let menu = gtk::PopoverMenu::from_model(Some(&context_menu(&self.text().menu)));
        menu.set_has_arrow(false);
        menu.set_halign(gtk::Align::Start);
        // The keys need the actions again once the menu is gone.
        let weak = self.downgrade();
        menu.connect_closed(move |_| {
            if let Some(view) = weak.upgrade() {
                for action in [CUT, COPY, DELETE] {
                    view.action_set_enabled(action, true);
                }
            }
        });
        self.pop_up(menu.upcast_ref(), at);
    }

    /// Opens `popover` over the page for one use.
    fn pop_up(&self, popover: &gtk::Popover, at: Option<(f64, f64)>) {
        let caret = self.area(self.caret_spot());
        let (x, y, height) = match (at, caret) {
            (Some((x, y)), _) => (x, y, 1.0),
            (None, Some(area)) => (area.x, area.y, area.height),
            (None, None) => (0.0, 0.0, 1.0),
        };
        let place = gdk::Rectangle::new(x as i32, y as i32, 1, height as i32);
        popover.set_parent(self);
        let area = self.text().area.upgrade();
        let place = area.map_or(place, |area| area.within(&place));
        popover.set_pointing_to(Some(&place));
        popover.connect_closed(|popover| {
            // GTK still uses the popover while it closes, and an entry of a menu
            // finds its action through the parent.
            let popover = popover.clone();
            glib::idle_add_local_once(move || popover.unparent());
        });
        popover.popup();
    }
}

fn sign(way: Way) -> i32 {
    match way {
        Way::Back => -1,
        Way::Forward => 1,
    }
}

fn plain(iter: &gtk::TextIter) -> Spot {
    Spot {
        offset: usize::try_from(iter.offset()).unwrap_or(0),
        upstream: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: ModifierType = ModifierType::empty();
    const SHIFT: ModifierType = ModifierType::SHIFT_MASK;
    const CONTROL: ModifierType = ModifierType::CONTROL_MASK;

    fn moves(step: Step, extend: bool) -> Option<Command> {
        Some(Command::Move { step, extend })
    }

    #[test]
    fn every_way_to_move_has_a_key_and_shift_selects() {
        for (key, state, step) in [
            (Key::Left, NONE, Step::Letter(Way::Back)),
            (Key::KP_Right, NONE, Step::Letter(Way::Forward)),
            (Key::Left, CONTROL, Step::Word(Way::Back)),
            (Key::Right, CONTROL, Step::Word(Way::Forward)),
            (Key::Up, NONE, Step::Line(Way::Back)),
            (Key::Down, NONE, Step::Line(Way::Forward)),
            (Key::Down, CONTROL, Step::Paragraph(Way::Forward)),
            (Key::Home, NONE, Step::LineEdge(Way::Back)),
            (Key::End, NONE, Step::LineEdge(Way::Forward)),
            (Key::Home, CONTROL, Step::Book(Way::Back)),
            (Key::End, CONTROL, Step::Book(Way::Forward)),
            (Key::Page_Up, NONE, Step::Page(Way::Back)),
            (Key::Page_Down, NONE, Step::Page(Way::Forward)),
        ] {
            assert_eq!(command(key, state), moves(step, false), "{key:?}");
            assert_eq!(command(key, state | SHIFT), moves(step, true), "{key:?}");
        }
    }

    #[test]
    fn the_keys_of_the_window_are_left_to_it() {
        assert_eq!(command(Key::Page_Down, CONTROL), None);
        assert_eq!(command(Key::b, CONTROL), None);
        assert_eq!(command(Key::Left, ModifierType::ALT_MASK), None);
        assert_eq!(command(Key::Tab, NONE), None, "Tab leaves the text");
        assert_eq!(command(Key::Escape, NONE), None);
        assert_eq!(command(Key::a, NONE), None);
    }

    #[test]
    fn the_lock_keys_change_nothing() {
        let state = ModifierType::LOCK_MASK;
        assert_eq!(command(Key::Return, state), Some(Command::NewLine));
    }

    #[test]
    fn deletions_follow_the_modifiers() {
        for (state, back, forward) in [
            (NONE, Step::Letter(Way::Back), Step::Letter(Way::Forward)),
            (CONTROL, Step::Word(Way::Back), Step::Word(Way::Forward)),
            (
                CONTROL | SHIFT,
                Step::Paragraph(Way::Back),
                Step::Paragraph(Way::Forward),
            ),
        ] {
            assert_eq!(command(Key::BackSpace, state), Some(Command::Delete(back)));
            assert_eq!(command(Key::Delete, state), Some(Command::Delete(forward)));
        }
        assert_eq!(command(Key::Delete, SHIFT), Some(Command::Cut));
        assert_eq!(command(Key::Insert, SHIFT), Some(Command::Paste));
        assert_eq!(command(Key::Insert, CONTROL), Some(Command::Copy));
    }
}
