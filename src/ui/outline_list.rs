//! The Outline (Scaletta): the book as a list of lines that are written in place
//! (OUT-01, OUT-04, mockup 16).
//!
//! Every line asks for its sketch, what happens there, and for nothing else. A
//! chapter that has a title shows it above; it is given with Rename, not here. Only
//! the scenes of a screenplay have a second field, their heading. The list holds no
//! copy of the book: it shows the outline it is given, tells its owner what
//! the author typed and which command a key gave, and is shown the result.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::{gettext, ngettext, pgettext};
use gtk::prelude::*;
use gtk::{gdk, glib};
use stesura_core::manuscript::{OutlineChapter, OutlineSection};
use stesura_core::page_kind::PageRole;
use stesura_core::screenplay::counts::Eighths;

use super::card_edit::{self, CardEdit};
use super::sketch_field::SketchField;
use super::structure_edit::{is_script, lines_of, Line};
use super::structure_face::{Callbacks, LineFields, Menus};
use super::structure_keys::{key_of, StructureKey};
use super::title_field::TitleField;
use super::{chapter_label, corner_status, outline_paste};

/// Width of the number column and of the letter column under the titles.
const NUMBER_WIDTH: i32 = 30;
const LETTER_WIDTH: i32 = 24;
/// Space above a chapter.
const CHAPTER_SPACE: i32 = 12;
/// Space between a mark and its line.
const MARK_GAP: i32 = 14;

/// What a row has beside its sketch.
enum Head {
    /// The title of a chapter, hidden while there is none.
    Chapter(gtk::Label),
    /// The heading of a scene, which is written in place.
    Scene(TitleField),
    /// A section has its sketch alone.
    Section,
}

struct Row {
    line: Cell<Line>,
    root: gtk::Box,
    mark: gtk::Button,
    /// The number of a chapter or the letter of a section.
    number: gtk::Label,
    head: Head,
    sketch: SketchField,
    words: gtk::Label,
}

/// The list.
pub(super) struct OutlineList {
    root: gtk::Box,
    rows: RefCell<Vec<Rc<Row>>>,
    callbacks: Callbacks,
    menus: Menus,
    composing: Rc<Cell<bool>>,
    /// Whether the lines are the scenes of a screenplay, which have a heading each.
    of_scenes: Cell<bool>,
}

impl OutlineList {
    /// An empty list.
    pub(super) fn new(callbacks: Callbacks, menus: Menus) -> Rc<Self> {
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
            menus,
            composing: Rc::new(Cell::new(false)),
            of_scenes: Cell::new(false),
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
    pub(super) fn show(self: &Rc<Self>, outline: &[OutlineChapter], lengths: &[Eighths]) {
        let lines: Vec<Line> = outline.iter().flat_map(lines_of).collect();
        self.of_scenes.set(outline.iter().any(is_script));
        let same = {
            let rows = self.rows.borrow();
            let kinds = rows.iter().map(|row| row.has_head());
            kinds.eq(lines.iter().map(|line| self.needs_head(*line)))
        };
        if !same {
            self.build(&lines);
        }
        let rows = self.rows.borrow().clone();
        let mut rows = rows.into_iter();
        // One row per line, in the order of `lines_of`.
        for chapter in outline {
            if is_script(chapter) {
                for (scene, row) in chapter.sections.iter().zip(rows.by_ref()) {
                    let length = lengths.get(scene.ordinal).copied();
                    row.show_scene(scene, length.unwrap_or_default());
                }
                continue;
            }
            if let Some(row) = rows.next() {
                row.show_chapter(chapter);
            }
            for (section, row) in chapter.sections.iter().zip(rows.by_ref()) {
                row.show_section(chapter.role, section);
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
            old.into_iter().rev().partition(|row| row.has_head());
        let mut rows = Vec::with_capacity(lines.len());
        for line in lines {
            let kept = if self.needs_head(*line) {
                chapters.pop()
            } else {
                sections.pop()
            };
            let row = kept.unwrap_or_else(|| self.row(*line));
            self.root.append(&row.root);
            rows.push(row);
        }
        self.rows.replace(rows);
    }

    /// Whether `line` is a chapter or a scene, which stand out from the sections.
    fn needs_head(&self, line: Line) -> bool {
        self.of_scenes.get() || matches!(line, Line::Chapter(_))
    }

    fn row(self: &Rc<Self>, line: Line) -> Rc<Row> {
        let head = match line {
            _ if self.of_scenes.get() => {
                let heading = TitleField::new(&self.composing);
                heading.set_prompt(&scene_prompt());
                Head::Scene(heading)
            }
            Line::Chapter(_) => Head::Chapter(title_label()),
            Line::Section(_) => Head::Section,
        };
        let sketch = SketchField::new(&self.composing);
        let menu = match line {
            Line::Chapter(_) => &self.menus.chapter,
            Line::Section(_) => &self.menus.section,
        };
        sketch.text().set_extra_menu(Some(menu));
        if let Head::Scene(heading) = &head {
            heading.text().set_extra_menu(Some(menu));
        }
        let row = Rc::new(Row::new(line, head, sketch));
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
        if let Some(heading) = row.heading() {
            let left = Rc::downgrade(self);
            let of = Rc::downgrade(row);
            heading.text().connect_has_focus_notify(move |text| {
                if let (false, Some(this), Some(row)) =
                    (text.has_focus(), left.upgrade(), of.upgrade())
                {
                    this.commit(&row);
                }
            });
        }
    }

    /// Tells the owner a heading that was typed and is not in the book yet.
    fn commit(&self, row: &Row) {
        if let Some(typed) = row.heading().and_then(TitleField::take_typed) {
            (self.callbacks.on_title)(row.line.get(), &typed);
        }
    }

    /// Tells the owner the heading that is being typed, before a command or Undo.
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
    /// the heading of a scene or at the end of any other sketch. `false`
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
        match (row.heading(), offset) {
            (Some(heading), None) => heading.focus(),
            _ => row.sketch.focus_at(offset),
        }
        true
    }

    /// Runs what the key means here. `false` leaves it to the field.
    fn pressed(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> bool {
        // While the input method composes, every key belongs to it.
        if self.composing.get() {
            return false;
        }
        let Some(row) = self.focused_row() else {
            return false;
        };
        let paste = gdk::ModifierType::CONTROL_MASK;
        let held = state & gtk::accelerator_get_default_mod_mask();
        if held == paste && matches!(key, gdk::Key::v | gdk::Key::V) && !row.mark.has_focus() {
            self.paste(&row);
            return true;
        }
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

    /// Pastes in the field with the focus. The items of a list become lines after
    /// `row` instead, or in its place while it is empty.
    fn paste(self: &Rc<Self>, row: &Row) {
        let line = row.line.get();
        let heading = row.heading().map(|heading| heading.text().clone());
        let field = match heading.filter(|heading| heading.has_focus()) {
            Some(heading) => heading.upcast::<gtk::Widget>(),
            None => row.sketch.text().clone().upcast(),
        };
        let weak = Rc::downgrade(self);
        outline_paste::paste(&field, false, move |entries| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            let lines: Vec<Line> = {
                let rows = this.rows.borrow();
                rows.iter().map(|row| row.line.get()).collect()
            };
            let chapters = lines.iter().filter_map(|line| match line {
                Line::Chapter(chapter) => Some(*chapter),
                Line::Section(_) => None,
            });
            if let Some(to) = card_edit::after(chapters, line) {
                let on = card_edit::card_of(line);
                (this.callbacks.on_cards)(CardEdit::Paste { entries, to, on });
            }
        });
    }

    /// Goes from the edge of a field to the field above or below. `false` inside
    /// a field, where the arrow keys move the caret, and at the ends of the list.
    fn step_field(&self, row: &Rc<Row>, up: bool) -> bool {
        let in_heading = row.heading().is_some_and(|h| h.text().has_focus());
        if !in_heading && !row.sketch.at_edge(up) {
            return false;
        }
        match (row.heading(), in_heading, up) {
            (Some(_), true, false) => {
                row.sketch.focus_at(Some(0));
                return true;
            }
            (Some(heading), false, true) => {
                heading.focus();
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
        match next.heading() {
            Some(heading) if !up => heading.focus(),
            _ => next.sketch.focus_at((!up).then_some(0)),
        }
        true
    }

    /// The fields of each line in order: the heading of a scene, and the
    /// sketch. For the smoke.
    pub(super) fn fields(&self) -> Vec<LineFields> {
        let rows = self.rows.borrow();
        let field = |row: &Rc<Row>| {
            let heading = row.heading().map(|heading| heading.text().clone());
            (row.line.get(), heading, row.sketch.text().clone())
        };
        rows.iter().map(field).collect()
    }
}

/// The title of a chapter, which is read here and given with Rename.
fn title_label() -> gtk::Label {
    let title = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .visible(false)
        .build();
    title.add_css_class("outline-title");
    title
}

/// The words in place of the sketch of a chapter that has none: the first words
/// of its text, when no section shows them, or the question it answers.
pub(super) fn chapter_prompt(chapter: &OutlineChapter) -> String {
    if !chapter.opening.is_empty() {
        return quoted(&chapter.opening);
    }
    gettext("What happens here…")
}

/// The words in place of the heading of a scene that has none.
pub(super) fn scene_prompt() -> String {
    pgettext("a scene without a heading", "New scene")
}

/// The words in place of the note of a scene that has none: its first words.
pub(super) fn scene_note_prompt(scene: &OutlineSection) -> String {
    if scene.opening.is_empty() {
        return gettext("What happens in this scene?");
    }
    quoted(&scene.opening)
}

/// The length of a scene: "1 2/8 pages", "4/8 page".
pub(super) fn scene_length(length: Eighths) -> String {
    let count = if length.0 > 8 { 2 } else { 1 };
    let words = ngettext("{length} page", "{length} pages", count);
    words.replace("{length}", &length.to_string())
}

/// The words in place of the sketch of a section that has none.
pub(super) fn section_prompt(section: &OutlineSection) -> String {
    if section.opening.is_empty() {
        return gettext("What happens in this section?");
    }
    quoted(&section.opening)
}

pub(super) fn quoted(text: &str) -> String {
    pgettext("the first words of a text", "“{text}”").replace("{text}", text)
}

/// "3,410 words".
pub(super) fn word_count(words: usize) -> String {
    let plural_count = u32::try_from(words).unwrap_or(u32::MAX);
    ngettext("{count} word", "{count} words", plural_count).replace("{count}", &number(words))
}

pub(super) fn number(words: usize) -> String {
    corner_status::grouped(u64::try_from(words).unwrap_or(u64::MAX))
}

/// The look of the first line of a chapter or a scene: space above, a large number.
fn show_number(root: &gtk::Box, mark: &gtk::Button, number: &gtk::Label) {
    mark.add_css_class("chapter-mark");
    number.set_width_request(NUMBER_WIDTH);
    number.add_css_class("outline-number");
    root.set_margin_top(CHAPTER_SPACE);
}

impl Row {
    fn new(line: Line, head: Head, sketch: SketchField) -> Self {
        let number = gtk::Label::builder().xalign(1.0).build();
        let mark = gtk::Button::builder()
            .child(&number)
            .valign(gtk::Align::Start)
            .tooltip_text(pgettext("command", "Go to Text"))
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
        match &head {
            Head::Section => {
                number.set_width_request(LETTER_WIDTH);
                number.add_css_class("section-letter");
                // The button is higher than a line; the letter stands on the line.
                number.set_valign(gtk::Align::Start);
                root.set_margin_start(NUMBER_WIDTH);
                body.append(sketch.widget());
                root.append(&words);
            }
            Head::Chapter(title) => {
                show_number(&root, &mark, &number);
                body.append(title);
                body.append(sketch.widget());
                root.append(&words);
            }
            Head::Scene(heading) => {
                show_number(&root, &mark, &number);
                let line = gtk::Box::new(gtk::Orientation::Horizontal, MARK_GAP);
                line.append(heading.text());
                line.append(&words);
                body.append(&line);
                body.append(sketch.widget());
            }
        }
        Self {
            line: Cell::new(line),
            root,
            mark,
            number,
            head,
            sketch,
            words,
        }
    }

    fn has_head(&self) -> bool {
        !matches!(self.head, Head::Section)
    }

    /// The field of the heading of a scene.
    fn heading(&self) -> Option<&TitleField> {
        match &self.head {
            Head::Scene(heading) => Some(heading),
            Head::Chapter(_) | Head::Section => None,
        }
    }

    fn show_chapter(&self, chapter: &OutlineChapter) {
        self.line.set(Line::Chapter(chapter.id));
        self.number
            .set_label(&chapter_label::list_mark(chapter.role));
        self.words.set_label(&word_count(chapter.words));
        let title = chapter.title.as_deref();
        if let Head::Chapter(label) = &self.head {
            let known = chapter_label::known_title(chapter.role, title);
            label.set_visible(known.is_some());
            label.set_label(&known.unwrap_or_default());
        }
        self.sketch.load(&chapter.sketch, &chapter_prompt(chapter));
        // The title has no focus of its own: the line and its sketch say it.
        self.name(&chapter_label::subject(chapter.role, title));
    }

    fn show_section(&self, chapter: PageRole, section: &OutlineSection) {
        self.line.set(Line::Section(section.place));
        let letter = chapter_label::section_letter(section.ordinal);
        self.number.set_label(&letter);
        self.words.set_label(&number(section.words));
        self.sketch.load(&section.sketch, &section_prompt(section));
        self.name(&chapter_label::section_name(chapter, section.ordinal));
    }

    fn show_scene(&self, scene: &OutlineSection, length: Eighths) {
        self.line.set(Line::Section(scene.place));
        self.number.set_label(&(scene.ordinal + 1).to_string());
        self.words.set_label(&scene_length(length));
        let name = chapter_label::scene_name(scene.ordinal);
        if let Some(heading) = self.heading() {
            heading.load(scene.scene.as_ref().map_or("", |head| &head.heading));
            let label = gtk::accessible::Property::Label(&name);
            heading.text().update_property(&[label]);
        }
        self.sketch.load(&scene.sketch, &scene_note_prompt(scene));
        self.name(&name);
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
