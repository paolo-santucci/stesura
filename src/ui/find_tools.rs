//! Find and Replace in the open book (FIND-01, BEN-10).
//!
//! Ctrl+F opens the bar and every letter typed in it goes to the first hit from
//! where the author was; Enter goes to the next one and Escape back to where they
//! were. The hits come from the session's own text, titles included; the caret
//! follows the hit on screen, so the panes and the status say where it is. A
//! writer who goes on from there, by leaving the bar for the text, finds the hit
//! selected.
//!
//! The search runs again before every step and after every change of the book, so
//! a step never uses a place the text no longer has.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::{gettext, ngettext};
use gtk::{gdk, gio, glib};
use stesura_core::editing_session::Replaced;
use stesura_core::manuscript::{Hit, HitPlace, Manuscript, Position, Query, SearchOptions};

use super::book_editor::BookEditor;
use super::find_bar::{FindBar, Steps, MATCH_CASE, WHOLE_WORDS};
use super::find_marks::{FindMarks, Place};
use super::find_origin::FindOrigin;
use super::title_marks::{TitleMark, TitleMarks};
use super::undo_toast::UndoToast;
use super::window_actions::WindowActions;
use super::{error_text, page_place, step_render};

/// The longest selection that Ctrl+F takes as the words to find.
const LONGEST_SELECTION: i32 = 100;

/// Find and Replace of one open book.
pub(super) struct FindTools {
    editor: Weak<BookEditor>,
    undo_toast: Rc<UndoToast>,
    bar: FindBar,
    marks: Rc<FindMarks>,
    options: Cell<SearchOptions>,
    /// The hits on the page, and the number of the one the author is at.
    hits: RefCell<Vec<Hit>>,
    current: Cell<Option<usize>>,
    /// Where the author was, from the moment the bar takes the focus until the
    /// text has it again.
    origin: RefCell<Option<FindOrigin>>,
    actions: WindowActions,
    /// The handler on the window, which outlives the book.
    focus_handler: RefCell<Option<glib::SignalHandlerId>>,
}

impl FindTools {
    /// Puts the closed bar under the header, connects the search button of the
    /// header to it and adds the actions to `window`.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        window: &adw::ApplicationWindow,
        undo_toast: Rc<UndoToast>,
    ) -> Rc<Self> {
        let this = Rc::new_cyclic(|weak: &Weak<Self>| Self {
            editor: Rc::downgrade(editor),
            undo_toast,
            bar: FindBar::new(),
            marks: FindMarks::new(&editor.view().buffer()),
            options: Cell::default(),
            hits: RefCell::default(),
            current: Cell::new(None),
            origin: RefCell::new(None),
            actions: actions(weak, window),
            focus_handler: RefCell::new(None),
        });
        let project = &editor.page().project;
        project.add_find_bar(&this.bar.bar);
        this.connect_bar();
        this.connect_keys(editor);

        let weak = Rc::downgrade(&this);
        let handler = window.connect_focus_widget_notify(move |_| {
            if let Some(this) = weak.upgrade() {
                this.focus_moved();
            }
        });
        this.focus_handler.replace(Some(handler));
        let weak = Rc::downgrade(&this);
        editor.connect_chrome_refreshed(move || {
            if let Some(this) = weak.upgrade() {
                this.refresh();
            }
        });
        // Another layout has labels of its own for the titles.
        let weak = Rc::downgrade(&this);
        editor.page().area.connect_shown(move || {
            if let Some(this) = weak.upgrade().filter(|this| this.bar.is_open()) {
                this.show_marks();
            }
        });
        // The hits are out of sight while another view is shown.
        let weak = Rc::downgrade(&this);
        let views = editor.page().hosts.views.stack();
        views.connect_visible_child_notify(move |_| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            if this.editor.upgrade().is_some_and(|e| !e.shows_manuscript()) {
                this.origin.take();
                this.bar.bar.set_search_mode(false);
            }
        });
        this
    }

    /// Takes the actions and the handler away from `window`.
    pub(super) fn uninstall(&self, window: &adw::ApplicationWindow) {
        self.actions.remove_from(window);
        if let Some(handler) = self.focus_handler.take() {
            window.disconnect(handler);
        }
    }

    /// The bar, for the regions of F6 and for the smoke.
    pub(super) fn bar(&self) -> &FindBar {
        &self.bar
    }

    /// The tags of the hits, for the smoke.
    pub(super) fn marks(&self) -> &FindMarks {
        &self.marks
    }

    // --- Connections ------------------------------------------------------------

    fn connect_bar(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let run = move |step: fn(&Self)| {
            let weak = weak.clone();
            move || {
                if let Some(this) = weak.upgrade() {
                    step(&this);
                }
            }
        };
        let bar = &self.bar;
        let changed = run(Self::opened_or_closed);
        bar.bar
            .connect_search_mode_enabled_notify(move |_| changed());
        let typed = run(Self::search_from_origin);
        bar.find.connect_changed(move |_| typed());
        let replace = run(Self::replace);
        bar.replacement.connect_activate({
            let replace = replace.clone();
            move |_| replace()
        });
        bar.replace.connect_clicked(move |_| replace());
        let replace_all = run(Self::replace_all);
        bar.replace_all.connect_clicked(move |_| replace_all());
        // The same commands as their keys, wherever the focus is.
        bar.find
            .connect_activate(|find| activate(find, "find-next"));
        bar.next.connect_clicked(|next| activate(next, "find-next"));
        bar.previous
            .connect_clicked(|previous| activate(previous, "find-previous"));
    }

    /// Shift+Enter in the find field, and Escape in the bar or in the text.
    fn connect_keys(self: &Rc<Self>, editor: &BookEditor) {
        let keys = gtk::ShortcutController::new();
        for trigger in ["<Shift>Return", "<Shift>KP_Enter"] {
            keys.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(trigger),
                Some(gtk::NamedAction::new("win.find-previous")),
            ));
        }
        self.bar.find.add_controller(keys);

        // After the widgets below, such as an input method that uses the key.
        let escape = |only_in_text: bool| {
            let weak = Rc::downgrade(self);
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                let this = weak.upgrade().filter(|this| {
                    key == gdk::Key::Escape
                        && this.bar.is_open()
                        && (!only_in_text || this.text_has_focus())
                });
                let Some(this) = this else {
                    return glib::Propagation::Proceed;
                };
                this.bar.bar.set_search_mode(false);
                glib::Propagation::Stop
            });
            keys
        };
        self.bar.bar.add_controller(escape(false));
        editor.page().project.widget().add_controller(escape(true));
    }

    // --- Opening and closing ----------------------------------------------------

    /// Ctrl+F and Ctrl+H: opens the bar, or starts again from the text. The focus
    /// goes to the find field, or to the other one when there are words to find.
    fn open(&self, to_replace: bool) {
        if !self.bar.is_open() {
            self.bar.bar.set_search_mode(true);
        } else if !self.bar.has_focus() {
            self.begin();
        }
        if to_replace && !self.bar.find.text().is_empty() {
            self.bar.focus(&self.bar.replacement);
        } else {
            self.bar.focus(&self.bar.find);
        }
    }

    /// Follows the bar, which its actions, the header button and Escape open and
    /// close.
    fn opened_or_closed(&self) {
        if self.bar.is_open() {
            self.begin();
        } else {
            self.end();
        }
    }

    /// Starts a search from where the author is, for the selected words when there
    /// are some.
    fn begin(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        editor.show_manuscript();
        self.origin.replace(Some(FindOrigin::capture(&editor)));
        self.bar.focus(&self.bar.find);
        match selected_words(&editor).filter(|words| *words != self.bar.find.text()) {
            // The change of the field searches.
            Some(words) => {
                self.bar.find.set_text(&words);
                self.bar.focus(&self.bar.find);
            }
            None => self.search_from_origin(),
        }
    }

    /// Takes every mark away and brings the author back to the text: where they
    /// were, or where they are when they have been in it since.
    fn end(&self) {
        self.set_hits(Vec::new(), None);
        let origin = self.origin.take();
        let Some(editor) = self.editor.upgrade().filter(|e| e.shows_manuscript()) else {
            return;
        };
        if let Some(origin) = origin {
            origin.restore(&editor);
        }
        editor.page().area.grab_focus();
    }

    /// The author left the bar for the text: they go on from the hit.
    fn focus_moved(&self) {
        if !self.text_has_focus() || self.origin.take().is_none() {
            return;
        }
        if let (Some(editor), Some(hit)) = (self.editor.upgrade(), self.current_hit()) {
            select(&editor, &hit);
        }
    }

    fn text_has_focus(&self) -> bool {
        let editor = self.editor.upgrade();
        editor.is_some_and(|editor| editor.surface().text().has_focus())
    }

    // --- Searching --------------------------------------------------------------

    fn query(&self) -> Query {
        Query::new(&self.bar.find.text(), self.options.get())
    }

    /// The text of the book now, with the hits in it.
    fn search(&self, editor: &BookEditor) -> (Manuscript, Vec<Hit>) {
        let manuscript = editor.session().borrow().manuscript().clone();
        let hits = manuscript.find(&self.query());
        (manuscript, hits)
    }

    fn current_hit(&self) -> Option<Hit> {
        self.hits.borrow().get(self.current.get()?).cloned()
    }

    /// The words to find changed: goes to the first hit from where the author was,
    /// or back there when there is none.
    fn search_from_origin(&self) {
        let Some(editor) = self.editor.upgrade().filter(|_| self.bar.is_open()) else {
            return;
        };
        let (manuscript, hits) = self.search(&editor);
        let start = self.origin.borrow().as_ref().map(FindOrigin::start);
        let from = match start {
            Some(start) => page_place::position(&editor, start),
            None => page_place::caret(&editor),
        };
        let next = from.and_then(|from| manuscript.next_hit(&hits, from));
        self.set_hits(hits, None);
        match next {
            Some(next) => self.go_to(&editor, next),
            None => {
                if let Some(origin) = self.origin.borrow().as_ref() {
                    origin.restore(&editor);
                }
                self.say_count(&editor);
            }
        }
    }

    /// The book may have changed: finds the hits again and stays where it is.
    fn refresh(&self) {
        let Some(editor) = self.editor.upgrade().filter(|_| self.bar.is_open()) else {
            return;
        };
        let (_, hits) = self.search(&editor);
        if *self.hits.borrow() == hits {
            return;
        }
        let standing = self.standing(&editor, &hits);
        self.set_hits(hits, standing);
    }

    /// The number in `hits` of the one the author is at: the hit on screen when
    /// the caret did not leave it, or another that starts at the caret.
    fn standing(&self, editor: &BookEditor, hits: &[Hit]) -> Option<usize> {
        let at = place(editor)?;
        let current = self.current_hit().filter(|hit| start_of(hit) == at);
        current
            .and_then(|current| hits.iter().position(|hit| *hit == current))
            .or_else(|| hits.iter().position(|hit| start_of(hit) == at))
    }

    /// Goes to the next hit or to the one before, around the ends of the book.
    /// With the bar closed it opens it, on the words it had.
    fn step(&self, forward: bool) {
        if !self.bar.is_open() {
            self.open(false);
            // It opened on the next hit, if there was something to find.
            if forward || self.current.get().is_none() {
                return;
            }
        }
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let (manuscript, hits) = self.search(&editor);
        let count = hits.len();
        let next = match (self.standing(&editor, &hits), place(&editor)) {
            (Some(at), _) if forward => Some((at + 1) % count),
            (Some(at), _) => Some((at + count - 1) % count),
            (None, Some(from)) if forward => manuscript.next_hit(&hits, from),
            (None, Some(from)) => manuscript.previous_hit(&hits, from),
            (None, None) => None,
        };
        self.set_hits(hits, None);
        match next {
            Some(next) => self.go_to(&editor, next),
            None => self.say_count(&editor),
        }
    }

    /// Shows hit number `index`. The caret goes to it; it is selected when the
    /// author is in the text.
    fn go_to(&self, editor: &BookEditor, index: usize) {
        self.current.set(Some(index));
        let Some(hit) = self.current_hit() else {
            return;
        };
        match hit.place {
            HitPlace::Title(_) => editor.place_in_chapter(hit.chapter),
            // Never the caret first and then the selection: the display server
            // can tell of the dropped one late, which drops the new one too.
            HitPlace::Text(_) if self.text_has_focus() => {
                select(editor, &hit);
                editor.surface().reveal_caret();
            }
            HitPlace::Text(_) => {
                page_place::put_caret(editor, start_of(&hit));
            }
        }
        self.show_current();
        self.say_count(editor);
    }

    // --- Replacing --------------------------------------------------------------

    /// Replaces the hit on screen and goes to the next one.
    fn replace(&self) {
        let (Some(editor), Some(hit)) = (self.editor.upgrade(), self.current_hit()) else {
            return;
        };
        let HitPlace::Text(range) = &hit.place else {
            return;
        };
        let text = self.bar.replacement.text();
        let result = {
            let mut session = editor.session().borrow_mut();
            session.replace_hit(&self.query(), &hit, &text, start_of(&hit))
        };
        let Some(done) = self.present(&editor, result) else {
            return;
        };
        let after = if done.replaced == 0 {
            let refused = stesura_core::Error::ProtectedContent;
            (editor.page().toast)(&error_text::message(&refused));
            range.end
        } else {
            range.start + text.chars().count()
        };
        let (manuscript, hits) = self.search(&editor);
        let from = Position {
            chapter: hit.chapter,
            offset: after,
        };
        let next = manuscript.next_hit(&hits, from);
        self.set_hits(hits, None);
        match next {
            Some(next) => self.go_to(&editor, next),
            None => self.say_count(&editor),
        }
    }

    /// Replaces every hit in the text, as one step for Undo.
    fn replace_all(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(caret) = place(&editor) else {
            return;
        };
        let text = self.bar.replacement.text();
        let result = {
            let mut session = editor.session().borrow_mut();
            session.replace_every_hit(&self.query(), &text, caret)
        };
        let Some(done) = self.present(&editor, result) else {
            return;
        };
        let message = replaced_message(&done);
        if done.outcome_changed {
            // The page went to the first replacement: back to the author's place.
            editor.surface().reveal_caret();
            let buffer = editor.view().buffer();
            self.undo_toast.offer(&buffer, &message);
        } else {
            (editor.page().toast)(&message);
        }
        self.say_count(&editor);
    }

    /// Shows the result of a replacement on the page, or why there is none.
    fn present(
        &self,
        editor: &Rc<BookEditor>,
        result: stesura_core::Result<Replaced>,
    ) -> Option<Done> {
        self.undo_toast.dismiss();
        match result {
            Ok(done) => Some(Done {
                replaced: done.replaced,
                refused: done.refused,
                outcome_changed: step_render::present_edit(editor, done.outcome),
            }),
            Err(error) => {
                (editor.page().toast)(&error_text::message(&error));
                None
            }
        }
    }

    // --- Showing ----------------------------------------------------------------

    /// Makes `hits` those on the page, with the author at number `current`.
    fn set_hits(&self, hits: Vec<Hit>, current: Option<usize>) {
        self.hits.replace(hits);
        self.current.set(current);
        self.show_marks();
    }

    /// Marks every hit on the page and in the titles.
    fn show_marks(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let places = {
            let registry = editor.registry().borrow();
            let hits = self.hits.borrow();
            let mut places = Vec::with_capacity(hits.len());
            let mut hits = hits.iter().peekable();
            // Both are in reading order, so one walk over the chapters is enough.
            for (chapter, span) in registry.tally().spans().chapters() {
                while let Some(hit) = hits.next_if(|hit| hit.chapter == chapter) {
                    places.extend(place_in_buffer(hit, span.start));
                }
            }
            places
        };
        self.marks.show(places);
        self.show_current();
    }

    /// Marks the hit the author is at, and brings the number and the buttons of
    /// the bar up to date.
    fn show_current(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let current = self.current_hit();
        let place = current.as_ref().and_then(|hit| {
            let registry = editor.registry().borrow();
            let span = registry.tally().spans().span(hit.chapter)?;
            place_in_buffer(hit, span.start)
        });
        self.marks.show_current(place);
        let (titles, in_text) = {
            let hits = self.hits.borrow();
            let in_text = hits
                .iter()
                .any(|hit| matches!(hit.place, HitPlace::Text(_)));
            (title_marks(&hits, self.current.get()), in_text)
        };
        editor.mark_titles(titles);
        let count = self.hits.borrow().len();
        let text = match self.current.get() {
            _ if self.bar.find.text().is_empty() || !self.bar.is_open() => String::new(),
            Some(current) => gettext("{number} of {count}")
                .replace("{number}", &(current + 1).to_string())
                .replace("{count}", &count.to_string()),
            None if count == 0 => gettext("No results"),
            None => ngettext("{count} result", "{count} results", plural(count))
                .replace("{count}", &count.to_string()),
        };
        self.bar.count.set_text(&text);
        self.bar.set_steps(Steps {
            go: count > 0,
            replace: current.is_some_and(|hit| matches!(hit.place, HitPlace::Text(_))),
            replace_all: in_text,
        });
    }

    /// Tells assistive technologies the number that the bar shows.
    fn say_count(&self, editor: &BookEditor) {
        let text = self.bar.count.text();
        if !text.is_empty() {
            editor.page().project.announce(&text);
        }
    }
}

/// What a replacement did, once the page shows it.
struct Done {
    replaced: usize,
    refused: usize,
    outcome_changed: bool,
}

/// The actions of the tools: the two that open the bar, the two that step and the
/// two options of a search.
fn actions(weak: &Weak<FindTools>, window: &adw::ApplicationWindow) -> WindowActions {
    let mut actions = WindowActions::default();
    type Step = fn(&FindTools);
    type Set = fn(&mut SearchOptions, bool);
    let steps: [(&str, Step); 4] = [
        ("find", |this| this.open(false)),
        ("find-replace", |this| this.open(true)),
        ("find-next", |this| this.step(true)),
        ("find-previous", |this| this.step(false)),
    ];
    for (name, step) in steps {
        let weak = weak.clone();
        actions.add(window, name, move || {
            if let Some(this) = weak.upgrade() {
                step(&this);
            }
        });
    }
    let options: [(&str, Set); 2] = [
        (MATCH_CASE, |options, on| options.match_case = on),
        (WHOLE_WORDS, |options, on| options.whole_words = on),
    ];
    for (name, set) in options {
        let action = gio::SimpleAction::new_stateful(name, None, &false.to_variant());
        let weak = weak.clone();
        action.connect_change_state(move |action, state| {
            let (Some(this), Some(state)) = (weak.upgrade(), state) else {
                return;
            };
            action.set_state(state);
            let mut options = this.options.get();
            set(&mut options, state.get().unwrap_or(false));
            this.options.set(options);
            this.search_from_origin();
        });
        actions.keep(window, action);
    }
    actions
}

/// Runs a window action from a widget of the bar.
fn activate(widget: &impl IsA<gtk::Widget>, name: &str) {
    // It is there as long as the bar is: both belong to the open book.
    if widget
        .activate_action(&format!("win.{name}"), None)
        .is_err()
    {
        debug_assert!(false, "{name} is an action of the open book");
    }
}

/// The caret, or the start of the selection.
fn place(editor: &BookEditor) -> Option<Position> {
    match page_place::selection(editor) {
        Some((start, _)) => Some(start),
        None => page_place::caret(editor),
    }
}

/// Where the caret stands at `hit`: at its first letter, or at that of the chapter
/// for a hit in the title.
fn start_of(hit: &Hit) -> Position {
    Position {
        chapter: hit.chapter,
        offset: match &hit.place {
            HitPlace::Title(_) => 0,
            HitPlace::Text(range) => range.start,
        },
    }
}

/// The buffer offsets of a hit in the text of a chapter that starts at `start`;
/// `None` for a hit in its title.
fn place_in_buffer(hit: &Hit, start: usize) -> Option<Place> {
    let HitPlace::Text(range) = &hit.place else {
        return None;
    };
    let offset = |at: usize| i32::try_from(start + at).ok();
    Some(offset(range.start)?..offset(range.end)?)
}

/// Selects `hit`, with the caret after it. A hit in a title is no text to select.
fn select(editor: &BookEditor, hit: &Hit) {
    let place = {
        let registry = editor.registry().borrow();
        let span = registry.tally().spans().span(hit.chapter);
        span.and_then(|span| place_in_buffer(hit, span.start))
    };
    if let Some(place) = place {
        let buffer = editor.view().buffer();
        buffer.select_range(
            &buffer.iter_at_offset(place.end),
            &buffer.iter_at_offset(place.start),
        );
    }
}

/// The selection as words to find: a short one, inside a paragraph.
fn selected_words(editor: &BookEditor) -> Option<String> {
    let buffer = editor.view().buffer();
    let (start, end) = buffer.selection_bounds()?;
    if end.offset() - start.offset() > LONGEST_SELECTION {
        return None;
    }
    let words = buffer.slice(&start, &end, true);
    (!words.contains(['\n', '\u{FFFC}'])).then(|| words.into())
}

/// The hits in the titles, by chapter.
fn title_marks(hits: &[Hit], current: Option<usize>) -> TitleMarks {
    let mut marks = TitleMarks::new();
    for (index, hit) in hits.iter().enumerate() {
        if let HitPlace::Title(range) = &hit.place {
            marks.entry(hit.chapter).or_default().push(TitleMark {
                range: range.clone(),
                current: current == Some(index),
            });
        }
    }
    marks
}

fn replaced_message(done: &Done) -> String {
    if done.refused > 0 {
        return gettext("Replaced: {count}. Not editable: {refused}.")
            .replace("{count}", &done.replaced.to_string())
            .replace("{refused}", &done.refused.to_string());
    }
    ngettext(
        "{count} occurrence replaced",
        "{count} occurrences replaced",
        plural(done.replaced),
    )
    .replace("{count}", &done.replaced.to_string())
}

/// A count as gettext takes it to choose a plural form.
fn plural(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
