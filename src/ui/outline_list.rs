//! The Outline (Scaletta): the book as a list of lines that are written in place
//! (OUT-01, OUT-04, mockup 16).
//!
//! A chapter has its title and its sketch, a section its sketch. The list holds
//! no copy of the book: it shows the outline it is given, tells its owner what
//! the author typed and which command a key gave, and is shown the result.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::{gettext, ngettext, pgettext};
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use stesura_core::manuscript::{OutlineChapter, OutlineSection};
use uuid::Uuid;

use super::sketch_field::SketchField;
use super::structure_edit::Line;
use super::structure_keys::{key_of, StructureKey};
use super::{chapter_label, corner_status};

/// Width of the number column and of the bullet column under the titles.
const NUMBER_WIDTH: i32 = 30;
const BULLET_WIDTH: i32 = 24;
/// Space above a chapter.
const CHAPTER_SPACE: i32 = 12;
/// Space between a mark and its line.
const MARK_GAP: i32 = 14;

/// Takes the title typed for a chapter.
type WriteTitle = Box<dyn Fn(Uuid, &str)>;
/// Takes the text a sketch now has.
type WriteSketch = Box<dyn Fn(Line, &str)>;

/// What the list asks of its owner.
pub(super) struct Callbacks {
    /// The author gave this chapter another title.
    pub(super) on_title: WriteTitle,
    /// The author typed in the sketch of this line, which now has this text.
    pub(super) on_sketch: WriteSketch,
    pub(super) on_key: Box<dyn Fn(Line, StructureKey)>,
    /// The focus entered this line.
    pub(super) on_line: Box<dyn Fn(Line)>,
}

/// The title of a chapter line. It is written as a whole, when it is left.
struct TitleField {
    text: gtk::Text,
    /// The title the book has, as last shown.
    shown: RefCell<String>,
}

struct Row {
    line: Cell<Line>,
    root: gtk::Box,
    mark: gtk::Button,
    /// The number of a chapter; a section has a bullet.
    number: gtk::Label,
    title: Option<TitleField>,
    sketch: SketchField,
    words: gtk::Label,
}

/// The list.
pub(super) struct OutlineList {
    root: gtk::Box,
    rows: RefCell<Vec<Rc<Row>>>,
    callbacks: Callbacks,
    /// What the context menus of the fields add.
    chapter_menu: gio::Menu,
    section_menu: gio::Menu,
    composing: Rc<Cell<bool>>,
}

impl OutlineList {
    /// An empty list. `chapter_menu` and `section_menu` extend the context menu
    /// of the fields of each kind of line.
    pub(super) fn new(
        callbacks: Callbacks,
        chapter_menu: gio::Menu,
        section_menu: gio::Menu,
    ) -> Rc<Self> {
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .accessible_role(gtk::AccessibleRole::List)
            .vexpand(true)
            .build();
        root.add_css_class("page-list");
        root.update_property(&[gtk::accessible::Property::Label(&gettext("Outline"))]);
        let this = Rc::new(Self {
            root,
            rows: RefCell::new(Vec::new()),
            callbacks,
            chapter_menu,
            section_menu,
            composing: Rc::new(Cell::new(false)),
        });
        let keys = gtk::EventControllerKey::new();
        // Before the fields, which have a meaning of their own for Tab and Enter.
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&this);
        keys.connect_key_pressed(move |_, key, _, state| {
            let stop = weak.upgrade().is_some_and(|this| this.pressed(key, state));
            if stop {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        this.root.add_controller(keys);
        this
    }

    pub(super) fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Shows `outline`. The rows stay while the lines are of the same kinds in the
    /// same order, so that the caret and the input method in one are left alone.
    pub(super) fn show(self: &Rc<Self>, outline: &[OutlineChapter]) {
        let lines: Vec<Line> = outline.iter().flat_map(lines_of).collect();
        let same = {
            let rows = self.rows.borrow();
            let kinds = rows.iter().map(|row| row.title.is_some());
            kinds.eq(lines.iter().map(|line| matches!(line, Line::Chapter(_))))
        };
        if !same {
            self.build(&lines);
        }
        let rows = self.rows.borrow().clone();
        let mut rows = rows.into_iter();
        // One row per line, in the order of `lines_of`.
        for (index, chapter) in outline.iter().enumerate() {
            if let Some(row) = rows.next() {
                row.show_chapter(index + 1, chapter);
            }
            for (section, row) in chapter.sections.iter().zip(rows.by_ref()) {
                row.show_section(index + 1, section);
            }
        }
    }

    fn build(self: &Rc<Self>, lines: &[Line]) {
        let old = self.rows.take();
        for row in &old {
            self.root.remove(&row.root);
        }
        // Rows of a kind are used again: one changed line makes no other anew.
        let (mut chapters, mut sections): (Vec<_>, Vec<_>) =
            old.into_iter().rev().partition(|row| row.title.is_some());
        let mut rows = Vec::with_capacity(lines.len());
        for line in lines {
            let kept = match line {
                Line::Chapter(_) => chapters.pop(),
                Line::Section(_) => sections.pop(),
            };
            let row = kept.unwrap_or_else(|| self.row(*line));
            self.root.append(&row.root);
            rows.push(row);
        }
        self.rows.replace(rows);
    }

    fn row(self: &Rc<Self>, line: Line) -> Rc<Row> {
        let is_chapter = matches!(line, Line::Chapter(_));
        let title = is_chapter.then(TitleField::new);
        let sketch = SketchField::new(&self.composing);
        let menu = if is_chapter {
            &self.chapter_menu
        } else {
            &self.section_menu
        };
        sketch.text().set_extra_menu(Some(menu));
        if let Some(title) = &title {
            title.text.set_extra_menu(Some(menu));
        }
        let row = Rc::new(Row::new(line, title, sketch));
        self.connect(&row);
        row
    }

    fn connect(self: &Rc<Self>, row: &Rc<Row>) {
        let edited = Rc::downgrade(self);
        let of = Rc::downgrade(row);
        row.sketch.connect_edited(move |text| {
            if let (Some(this), Some(row)) = (edited.upgrade(), of.upgrade()) {
                (this.callbacks.on_sketch)(row.line.get(), text);
            }
        });
        let opened = Rc::downgrade(self);
        let of = Rc::downgrade(row);
        row.mark.connect_clicked(move |_| {
            if let (Some(this), Some(row)) = (opened.upgrade(), of.upgrade()) {
                (this.callbacks.on_key)(row.line.get(), StructureKey::Open);
            }
        });
        let entered = Rc::downgrade(self);
        let of = Rc::downgrade(row);
        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(move |_| {
            if let (Some(this), Some(row)) = (entered.upgrade(), of.upgrade()) {
                (this.callbacks.on_line)(row.line.get());
            }
        });
        row.root.add_controller(focus);
        if let Some(title) = &row.title {
            title.text.connect_preedit_changed({
                let composing = self.composing.clone();
                move |_, preedit| composing.set(!preedit.is_empty())
            });
            let left = Rc::downgrade(self);
            let of = Rc::downgrade(row);
            title.text.connect_has_focus_notify(move |text| {
                if let (false, Some(this), Some(row)) =
                    (text.has_focus(), left.upgrade(), of.upgrade())
                {
                    this.commit(&row);
                }
            });
        }
    }

    /// Tells the owner a title that was typed and is not in the book yet.
    fn commit(&self, row: &Row) {
        let (Line::Chapter(chapter), Some(title)) = (row.line.get(), &row.title) else {
            return;
        };
        let typed = title.text.text();
        if typed.trim() != title.shown.borrow().as_str() {
            title.shown.replace(typed.trim().to_owned());
            (self.callbacks.on_title)(chapter, typed.trim());
        }
    }

    /// Tells the owner the title that is being typed, before a command or Undo.
    pub(super) fn commit_title(&self) {
        let row = self.focused_row();
        if let Some(row) = row {
            self.commit(&row);
        }
    }

    fn focused_row(&self) -> Option<Rc<Row>> {
        let child = self.root.focus_child()?;
        let rows = self.rows.borrow();
        let mut holding = rows.iter().filter(|row| row.root == child);
        holding.next().cloned()
    }

    /// Puts the caret in `line`: in its sketch at `offset` or, without one, in
    /// the title of a chapter or at the end of the sketch of a section. `false`
    /// when the list does not show the line.
    pub(super) fn focus_line(&self, line: Line, offset: Option<usize>) -> bool {
        let row = {
            let rows = self.rows.borrow();
            let mut same = rows.iter().filter(|row| row.line.get() == line);
            same.next().cloned()
        };
        let Some(row) = row else {
            return false;
        };
        match (&row.title, offset) {
            (Some(title), None) => title.focus(),
            _ => row.sketch.focus_at(offset),
        }
        true
    }

    /// Runs what the key means here. `false` leaves it to the field.
    fn pressed(&self, key: gdk::Key, state: gdk::ModifierType) -> bool {
        // While the input method composes, every key belongs to it.
        if self.composing.get() {
            return false;
        }
        let Some(row) = self.focused_row() else {
            return false;
        };
        if let Some(command) = key_of(key, state) {
            // Tab and Enter on the mark are those of any button.
            let on_mark = row.mark.has_focus();
            if on_mark && matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) {
                return false;
            }
            (self.callbacks.on_key)(row.line.get(), command);
            return true;
        }
        let up = match key {
            gdk::Key::Up | gdk::Key::KP_Up => true,
            gdk::Key::Down | gdk::Key::KP_Down => false,
            _ => return false,
        };
        let held = state & gtk::accelerator_get_default_mod_mask();
        held.is_empty() && self.step_field(&row, up)
    }

    /// Goes from the edge of a field to the field above or below. `false` inside
    /// a field, where the arrow keys move the caret, and at the ends of the list.
    fn step_field(&self, row: &Rc<Row>, up: bool) -> bool {
        let in_title = row.title.as_ref().is_some_and(|t| t.text.has_focus());
        if !in_title && !row.sketch.at_edge(up) {
            return false;
        }
        match (&row.title, in_title, up) {
            (Some(_), true, false) => {
                row.sketch.focus_at(Some(0));
                return true;
            }
            (Some(title), false, true) => {
                title.focus();
                return true;
            }
            _ => {}
        }
        let next = {
            let rows = self.rows.borrow();
            let index = rows.iter().position(|other| Rc::ptr_eq(other, row));
            let index = index.and_then(|at| if up { at.checked_sub(1) } else { Some(at + 1) });
            index.and_then(|index| rows.get(index).cloned())
        };
        let Some(next) = next else {
            return false;
        };
        match &next.title {
            Some(title) if !up => title.focus(),
            _ => next.sketch.focus_at((!up).then_some(0)),
        }
        true
    }

    /// The fields of each line in order: the title, if it has one, and the
    /// sketch. For the smoke.
    pub(super) fn fields(&self) -> Vec<(Line, Option<gtk::Text>, gtk::TextView)> {
        let rows = self.rows.borrow();
        let field = |row: &Rc<Row>| {
            let title = row.title.as_ref().map(|title| title.text.clone());
            (row.line.get(), title, row.sketch.text().clone())
        };
        rows.iter().map(field).collect()
    }
}

/// The lines of a chapter: its own, then one for each section.
fn lines_of(chapter: &OutlineChapter) -> Vec<Line> {
    let sections = chapter.sections.iter();
    let sections = sections.map(|section| Line::Section(section.place));
    std::iter::once(Line::Chapter(chapter.id))
        .chain(sections)
        .collect()
}

/// The words in place of the sketch of a chapter that has none: the first words
/// of its text, when no section shows them, or the question it answers.
pub(super) fn chapter_prompt(chapter: &OutlineChapter) -> String {
    if chapter.sections.is_empty() && !chapter.opening.is_empty() {
        return quoted(&chapter.opening);
    }
    gettext("What happens here…")
}

/// The words in place of the sketch of a section that has none.
pub(super) fn section_prompt(section: &OutlineSection) -> String {
    if section.opening.is_empty() {
        return gettext("What happens in this section?");
    }
    quoted(&section.opening)
}

fn quoted(text: &str) -> String {
    pgettext("the first words of a text", "“{text}”").replace("{text}", text)
}

/// "3,410 words".
pub(super) fn word_count(words: usize) -> String {
    let plural_count = u32::try_from(words).unwrap_or(u32::MAX);
    ngettext("{count} word", "{count} words", plural_count).replace("{count}", &number(words))
}

fn number(words: usize) -> String {
    corner_status::grouped(u64::try_from(words).unwrap_or(u64::MAX))
}

impl TitleField {
    fn new() -> Self {
        let text = gtk::Text::builder()
            .placeholder_text(gettext("Untitled chapter"))
            .enable_undo(false)
            .hexpand(true)
            .build();
        text.add_css_class("outline-title");
        Self {
            text,
            shown: RefCell::new(String::new()),
        }
    }

    /// Shows the title of the book. One that is being typed stays, unless the
    /// book has another title by now.
    fn load(&self, title: &str) {
        let is_typed = self.text.text().trim() != self.shown.borrow().as_str();
        if is_typed && *self.shown.borrow() == title {
            return;
        }
        self.shown.replace(title.to_owned());
        if self.text.text() != title {
            let caret = self.text.position();
            self.text.set_text(title);
            self.text.set_position(caret);
        }
    }

    fn focus(&self) {
        self.text.grab_focus_without_selecting();
        self.text.set_position(-1);
    }
}

impl Row {
    fn new(line: Line, title: Option<TitleField>, sketch: SketchField) -> Self {
        let number = gtk::Label::builder().xalign(1.0).build();
        let mark = gtk::Button::builder()
            .child(&number)
            .valign(gtk::Align::Start)
            .tooltip_text(gettext("Go to Text"))
            .build();
        for class in ["flat", "outline-mark", "page-ornament"] {
            mark.add_css_class(class);
        }
        let words = gtk::Label::builder()
            .xalign(1.0)
            .valign(gtk::Align::Start)
            .build();
        for class in ["caption", "numeric", "page-muted"] {
            words.add_css_class(class);
        }
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(MARK_GAP)
            .accessible_role(gtk::AccessibleRole::ListItem)
            .build();
        root.add_css_class("outline-line");
        root.append(&mark);
        root.append(&body);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, MARK_GAP);
        body.append(&head);
        match &title {
            Some(title) => {
                number.set_width_request(NUMBER_WIDTH);
                root.set_margin_top(CHAPTER_SPACE);
                number.add_css_class("outline-number");
                head.append(&title.text);
                head.append(&words);
                body.append(sketch.widget());
            }
            None => {
                number.set_width_request(BULLET_WIDTH);
                number.set_label("•");
                root.set_margin_start(NUMBER_WIDTH);
                head.append(sketch.widget());
                head.append(&words);
            }
        }
        Self {
            line: Cell::new(line),
            root,
            mark,
            number,
            title,
            sketch,
            words,
        }
    }

    fn show_chapter(&self, index: usize, chapter: &OutlineChapter) {
        self.line.set(Line::Chapter(chapter.id));
        let name = chapter_label::numbered(index);
        self.number.set_label(&index.to_string());
        self.words.set_label(&word_count(chapter.words));
        if let Some(title) = &self.title {
            title.load(chapter.title.as_deref().unwrap_or_default());
            let label = gtk::accessible::Property::Label(&name);
            title.text.update_property(&[label]);
        }
        self.sketch.load(&chapter.sketch, &chapter_prompt(chapter));
        self.name(&name);
    }

    fn show_section(&self, chapter: usize, section: &OutlineSection) {
        self.line.set(Line::Section(section.place));
        self.words.set_label(&number(section.words));
        self.sketch.load(&section.sketch, &section_prompt(section));
        self.name(&chapter_label::section_name(chapter, section.place.index));
    }

    fn name(&self, name: &str) {
        self.sketch.set_name(&chapter_label::sketch_name(name));
        let label = gtk::accessible::Property::Label(name);
        self.root.update_property(&[label]);
        let go = pgettext("go to a chapter or a section", "Go to {place}").replace("{place}", name);
        let label = gtk::accessible::Property::Label(&go);
        self.mark.update_property(&[label]);
    }
}
