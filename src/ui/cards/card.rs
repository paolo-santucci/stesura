//! One card: a chapter or a section (bible 6.5, mockup 15).
//!
//! The heads are those of NEO. A chapter has its number and its words over a rule,
//! and its title under them only when it has one. A section has its letter alone;
//! its words are counted in the foot, and its first ones stand in the body until it
//! has a sketch.
//!
//! At rest a card is one thing: a click opens it to write on, and any part of it
//! can be dragged. Only an open card gives its fields to the pointer.

use std::cell::Cell;
use std::rc::Rc;

use gettextrs::{gettext, ngettext, pgettext};
use gtk::prelude::*;
use gtk::{gdk, graphene, gsk, pango};
use stesura_core::manuscript::{OutlineChapter, OutlineSection};
use stesura_core::page_kind::PageRole;

use crate::ui::chapter_label;
use crate::ui::outline_list::{chapter_prompt, section_prompt, word_count};
use crate::ui::page_theme::DRAG_SHADE;
use crate::ui::sketch_field::SketchField;
use crate::ui::structure_edit::Line;
use crate::ui::structure_face::Menus;
use crate::ui::title_field::TitleField;

/// Space between the parts of the head.
const HEAD_GAP: i32 = 8;
/// Space between the buttons of an open card.
const TOOL_GAP: i32 = 6;
/// Room round the picture of a dragged card, for its shadow and its corners.
const PICTURE_ROOM: f32 = 48.0;
/// The size of a dragged card for its own: it lies under the pointer, right over the
/// place to drop, and leaves the ends of the line there in sight.
const PICTURE_SCALE: f32 = 0.7;
/// How a dragged card leans, in degrees.
const PICTURE_ANGLE: f32 = -2.0;
/// The radius of the corners of a card (bible 6.5).
const RADIUS: f32 = 12.0;

/// What names the card.
enum Head {
    Chapter {
        number: gtk::Label,
        words: gtk::Label,
        title: TitleField,
        /// Holds the title; hidden when there is none and the card is at rest.
        heading: gtk::Overlay,
    },
    /// The letter of a section.
    Section(gtk::Label),
}

pub(super) struct Card {
    line: Cell<Line>,
    root: gtk::Box,
    head: Head,
    sketch: SketchField,
    foot: gtk::Label,
    /// The buttons, there while the card is open.
    tools: gtk::Box,
    text_button: gtk::Button,
    section_button: gtk::Button,
}

/// The picture of a dragged card and the point of it that is under the pointer.
pub(super) struct Picture {
    pub(super) paintable: Option<gdk::Paintable>,
    pub(super) hot: (i32, i32),
}

/// A button of an open card, with an access key in its label.
fn tool(label: &str) -> gtk::Button {
    let button = gtk::Button::with_mnemonic(label);
    // Tab goes from card to card, so the access key takes the place of the focus.
    button.set_focusable(false);
    button.add_css_class("card-tool");
    button
}

/// The field of a title with, until it has the focus, the whole title in its
/// place on as many lines as it needs: a field of one line cuts a long one.
fn wrapped(field: &gtk::Text) -> gtk::Overlay {
    let whole = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    whole.add_css_class("card-title");
    field.set_valign(gtk::Align::Center);
    let show = {
        let whole = whole.downgrade();
        move |field: &gtk::Text| {
            let Some(whole) = whole.upgrade() else {
                return;
            };
            let title = field.text();
            whole.set_label(if title.is_empty() { " " } else { &title });
            let is_field = field.has_focus() || title.is_empty();
            field.set_opacity(f64::from(u8::from(is_field)));
            whole.set_opacity(f64::from(u8::from(!is_field)));
        }
    };
    show(field);
    field.connect_text_notify(show.clone());
    field.connect_has_focus_notify(show);
    let overlay = gtk::Overlay::builder().child(&whole).hexpand(true).build();
    overlay.add_overlay(field);
    overlay
}

impl Card {
    pub(super) fn new(line: Line, menus: &Menus, composing: &Rc<Cell<bool>>) -> Self {
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, HEAD_GAP);
        bar.add_css_class("card-head");
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .accessible_role(gtk::AccessibleRole::Group)
            .overflow(gtk::Overflow::Hidden)
            .build();
        root.add_css_class("book-card");
        root.append(&bar);
        let (head, menu) = match line {
            Line::Chapter(_) => {
                root.add_css_class("chapter");
                let number = gtk::Label::new(None);
                number.add_css_class("card-number");
                let words = gtk::Label::builder()
                    .xalign(1.0)
                    .hexpand(true)
                    .valign(gtk::Align::End)
                    .ellipsize(pango::EllipsizeMode::End)
                    .build();
                for class in ["card-words", "numeric"] {
                    words.add_css_class(class);
                }
                let title = TitleField::new(composing);
                title.set_prompt(&gettext("Title"));
                title.text().set_extra_menu(Some(&menus.chapter));
                let heading = wrapped(title.text());
                heading.add_css_class("card-heading");
                bar.append(&number);
                bar.append(&words);
                root.append(&heading);
                let head = Head::Chapter {
                    number,
                    words,
                    title,
                    heading,
                };
                (head, &menus.chapter)
            }
            Line::Section(_) => {
                let letter = gtk::Label::new(None);
                letter.add_css_class("section-letter");
                bar.append(&letter);
                (Head::Section(letter), &menus.section)
            }
        };
        let sketch = SketchField::new(composing);
        sketch.wrap_prompt();
        sketch.text().set_extra_menu(Some(menu));
        sketch.widget().set_vexpand(true);
        sketch.widget().add_css_class("card-body");
        let foot = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(pango::EllipsizeMode::End)
            // The head of a chapter counts its words.
            .visible(matches!(line, Line::Section(_)))
            .build();
        for class in ["card-foot", "numeric"] {
            foot.add_css_class(class);
        }
        let text_button = tool(&pgettext("button", "Go to _Text"));
        let section_button = tool(&pgettext("button", "_New Section"));
        let tools = gtk::Box::new(gtk::Orientation::Horizontal, TOOL_GAP);
        // Buttons side by side have one width (HIG), that of the longer label.
        tools.set_homogeneous(true);
        tools.set_halign(gtk::Align::Start);
        tools.add_css_class("card-tools");
        tools.append(&text_button);
        tools.append(&section_button);
        root.append(sketch.widget());
        root.append(&foot);
        root.append(&tools);
        let card = Self {
            line: Cell::new(line),
            root,
            head,
            sketch,
            foot,
            tools,
            text_button,
            section_button,
        };
        card.set_open(false);
        card
    }

    pub(super) fn line(&self) -> Line {
        self.line.get()
    }

    pub(super) fn widget(&self) -> &gtk::Box {
        &self.root
    }

    pub(super) fn sketch(&self) -> &SketchField {
        &self.sketch
    }

    pub(super) fn text_button(&self) -> &gtk::Button {
        &self.text_button
    }

    pub(super) fn section_button(&self) -> &gtk::Button {
        &self.section_button
    }

    /// Opens the card to write on it, or puts it at rest.
    pub(super) fn set_open(&self, open: bool) {
        if open {
            self.root.add_css_class("open");
        } else {
            self.root.remove_css_class("open");
        }
        self.tools.set_visible(open);
        self.sketch.widget().set_can_target(open);
        if let Head::Chapter { heading, .. } = &self.head {
            heading.set_can_target(open);
        }
        self.show_heading(open);
    }

    pub(super) fn has_title(&self) -> bool {
        self.title()
            .is_some_and(|title| title.text().text_length() > 0)
    }

    /// Shows the place of the title when there is one or when it is `wanted`.
    fn show_heading(&self, wanted: bool) {
        if let Head::Chapter { heading, .. } = &self.head {
            heading.set_visible(wanted || self.has_title());
        }
    }

    /// Takes the focus to the title of a chapter, also when it has none yet.
    pub(super) fn focus_title(&self) {
        if let Head::Chapter { title, .. } = &self.head {
            self.show_heading(true);
            title.focus();
        }
    }

    /// Takes the focus to the field at this point of the card at rest: the title of
    /// a chapter when it is there, the sketch otherwise.
    pub(super) fn focus_at(&self, x: f64, y: f64) {
        if let Head::Chapter { heading, .. } = &self.head {
            let point = graphene::Point::new(x as f32, y as f32);
            let bounds = heading.compute_bounds(&self.root);
            if heading.is_visible() && bounds.is_some_and(|bounds| bounds.contains_point(&point)) {
                self.focus_title();
                return;
            }
        }
        self.sketch.focus_at(None);
    }

    pub(super) fn title(&self) -> Option<&TitleField> {
        match &self.head {
            Head::Chapter { title, .. } => Some(title),
            Head::Section(_) => None,
        }
    }

    /// Shows `chapter` on the card of a chapter. A page that is not numbered has the
    /// name of its kind in the place of the number (ROW-04).
    pub(super) fn show_chapter(&self, chapter: &OutlineChapter) {
        self.line.set(Line::Chapter(chapter.id));
        let words = word_count(chapter.words);
        let count = u32::try_from(chapter.sections.len()).unwrap_or(u32::MAX);
        let sections = ngettext("{count} section", "{count} sections", count)
            .replace("{count}", &count.to_string());
        let counts = if count == 0 {
            words.clone()
        } else {
            pgettext("the length of a chapter, spoken", "{sections} · {words}")
                .replace("{sections}", &sections)
                .replace("{words}", &words)
        };
        let name = chapter_label::name(chapter.role);
        if let Head::Chapter {
            number,
            words: length,
            title,
            ..
        } = &self.head
        {
            number.set_label(&match chapter_label::list_number(chapter.role) {
                Some(figure) => figure.to_string(),
                None => name.clone(),
            });
            // As in NEO, a chapter without words has nothing there.
            length.set_label(if chapter.words == 0 { "" } else { &words });
            let text = chapter.title.as_deref().unwrap_or_default();
            title.load(text);
            title
                .text()
                .update_property(&[gtk::accessible::Property::Label(&name)]);
        }
        // Only a page of the story has sections.
        self.section_button
            .set_visible(chapter.role.kind.tells_story());
        self.show_heading(self.root.has_css_class("open"));
        self.sketch.load(&chapter.sketch, &chapter_prompt(chapter));
        self.name(&name, &counts);
    }

    /// Shows `section` of `chapter` on the card of a section.
    pub(super) fn show_section(&self, chapter: PageRole, section: &OutlineSection) {
        self.line.set(Line::Section(section.place));
        let counts = word_count(section.words);
        self.foot.set_label(&counts);
        if let Head::Section(letter) = &self.head {
            letter.set_label(&chapter_label::section_letter(section.ordinal));
        }
        self.sketch.load(&section.sketch, &section_prompt(section));
        let name = chapter_label::section_name(chapter, section.ordinal);
        self.name(&name, &counts);
    }

    fn name(&self, name: &str, counts: &str) {
        self.sketch.set_name(&chapter_label::sketch_name(name));
        let spoken = pgettext("a card, spoken", "{name}, {counts}")
            .replace("{name}", name)
            .replace("{counts}", counts);
        self.root
            .update_property(&[gtk::accessible::Property::Label(&spoken)]);
    }

    /// Whether the author has put nothing in the section of the card yet.
    pub(super) fn is_blank(&self, section: &OutlineSection) -> bool {
        section.words == 0 && self.sketch.text().buffer().char_count() == 0
    }

    /// Shows or hides that a drop goes into the chapter of the card.
    pub(super) fn mark_into(&self, shown: bool) {
        if shown {
            self.root.add_css_class("drop-into");
        } else {
            self.root.remove_css_class("drop-into");
        }
    }

    /// Shows the card as lifted from its place while it is dragged.
    pub(super) fn set_dragged(&self, dragged: bool) {
        if dragged {
            self.root.add_css_class("dragged");
        } else {
            self.root.remove_css_class("dragged");
        }
    }

    /// The picture that follows the pointer, which took the card at `x` and `y`: the
    /// card as it is now, small beside its place, which is `width` wide.
    pub(super) fn picture(&self, width: i32, x: f64, y: f64) -> Picture {
        let (own_width, own_height) = (self.root.width() as f32, self.root.height() as f32);
        let scale = PICTURE_SCALE * width as f32 / own_width.max(1.0);
        let (x, y) = (x as f32, y as f32);
        let (hot_x, hot_y) = (PICTURE_ROOM + x * scale, PICTURE_ROOM + y * scale);
        let snapshot = gtk::Snapshot::new();
        // It leans round the pointer, which so stays where it took the card.
        snapshot.translate(&graphene::Point::new(hot_x, hot_y));
        snapshot.rotate(PICTURE_ANGLE);
        snapshot.scale(scale, scale);
        snapshot.translate(&graphene::Point::new(-x, -y));
        let bounds = graphene::Rect::new(0.0, 0.0, own_width, own_height);
        let outline = gsk::RoundedRect::from_rect(bounds, RADIUS);
        snapshot.append_outset_shadow(&outline, &DRAG_SHADE, 0.0, 14.0, 0.0, 28.0);
        // Laid out and drawn here: the press leaves the card waiting for both, and
        // until then a paintable of the widget is empty.
        if let Some(board) = self.root.parent() {
            let place = self.root.compute_point(&board, &graphene::Point::zero());
            let place = place.unwrap_or_else(graphene::Point::zero);
            let (width, height) = (self.root.width(), self.root.height());
            self.root.measure(gtk::Orientation::Horizontal, -1);
            self.root.measure(gtk::Orientation::Vertical, width);
            let at = gtk::Allocation::new(place.x() as i32, place.y() as i32, width, height);
            self.root.size_allocate(&at, -1);
            snapshot.translate(&graphene::Point::new(-place.x(), -place.y()));
            board.snapshot_child(&self.root, &snapshot);
        }
        let size = graphene::Size::new(
            own_width * scale + 2.0 * PICTURE_ROOM,
            own_height * scale + 2.0 * PICTURE_ROOM,
        );
        Picture {
            paintable: snapshot.to_paintable(Some(&size)),
            hot: (hot_x.round() as i32, hot_y.round() as i32),
        }
    }
}
