//! One card: a chapter or a section (bible 6.5, mockup 15).
//!
//! The head names the card, the body is its sketch, the foot counts its words. A
//! section has no title, so its head shows the first words of its text.

use std::cell::Cell;
use std::rc::Rc;

use gettextrs::{gettext, ngettext, pgettext};
use gtk::prelude::*;
use gtk::{gdk, pango};
use stesura_core::manuscript::{OutlineChapter, OutlineSection};

use super::drop::Edge;
use crate::ui::chapter_label;
use crate::ui::outline_list::{quoted, word_count};
use crate::ui::sketch_field::SketchField;
use crate::ui::structure_edit::Line;
use crate::ui::structure_face::Menus;
use crate::ui::title_field::TitleField;

/// Space between the parts of the head.
const HEAD_GAP: i32 = 8;

/// What names the card.
enum Head {
    Chapter {
        number: gtk::Label,
        title: TitleField,
    },
    /// The first words of the text of a section.
    Section(gtk::Label),
}

pub(super) struct Card {
    line: Cell<Line>,
    root: gtk::Box,
    head: Head,
    sketch: SketchField,
    foot: gtk::Label,
    open: gtk::Button,
}

/// The style class that shows a place to drop.
fn edge_class(edge: Edge) -> &'static str {
    match edge {
        Edge::Before => "drop-before",
        Edge::After => "drop-after",
        Edge::Above => "drop-above",
        Edge::Below => "drop-below",
        Edge::Into => "drop-into",
    }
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
        let (head, menu) = match line {
            Line::Chapter(_) => {
                let number = gtk::Label::new(None);
                number.add_css_class("card-number");
                let title = TitleField::new(composing);
                title.text().set_extra_menu(Some(&menus.chapter));
                bar.append(&number);
                bar.append(&wrapped(title.text()));
                (Head::Chapter { number, title }, &menus.chapter)
            }
            Line::Section(_) => {
                let opening = gtk::Label::builder()
                    .xalign(0.0)
                    .hexpand(true)
                    .ellipsize(pango::EllipsizeMode::End)
                    .build();
                opening.add_css_class("card-opening");
                bar.append(&opening);
                (Head::Section(opening), &menus.section)
            }
        };
        let sketch = SketchField::new(composing);
        sketch.wrap_prompt();
        sketch.text().set_extra_menu(Some(menu));
        sketch.widget().set_vexpand(true);
        sketch.widget().add_css_class("card-body");
        let foot = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        for class in ["caption", "numeric"] {
            foot.add_css_class(class);
        }
        // Tab goes from card to card; the key of the button is Ctrl+Enter.
        let open = gtk::Button::builder()
            .icon_name("go-next-symbolic")
            .tooltip_text(gettext("Go to Text"))
            .focusable(false)
            .build();
        open.add_css_class("flat");
        let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        bottom.add_css_class("card-foot");
        bottom.append(&foot);
        bottom.append(&open);
        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .accessible_role(gtk::AccessibleRole::Group)
            .overflow(gtk::Overflow::Hidden)
            .build();
        root.add_css_class("book-card");
        root.append(&bar);
        root.append(sketch.widget());
        root.append(&bottom);
        Self {
            line: Cell::new(line),
            root,
            head,
            sketch,
            foot,
            open,
        }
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

    pub(super) fn open_button(&self) -> &gtk::Button {
        &self.open
    }

    pub(super) fn title(&self) -> Option<&TitleField> {
        match &self.head {
            Head::Chapter { title, .. } => Some(title),
            Head::Section(_) => None,
        }
    }

    /// Shows `chapter`, the one with this number, on the card of a chapter.
    pub(super) fn show_chapter(&self, index: usize, chapter: &OutlineChapter) {
        self.line.set(Line::Chapter(chapter.id));
        let words = word_count(chapter.words);
        let count = u32::try_from(chapter.sections.len()).unwrap_or(u32::MAX);
        let sections = ngettext("{count} section", "{count} sections", count)
            .replace("{count}", &count.to_string());
        let counts = if count == 0 {
            words
        } else {
            pgettext("the foot of a card", "{sections} · {words}")
                .replace("{sections}", &sections)
                .replace("{words}", &words)
        };
        self.foot.set_label(&counts);
        let name = chapter_label::numbered(index);
        if let Head::Chapter { number, title } = &self.head {
            number.set_label(&index.to_string());
            let text = chapter.title.as_deref().unwrap_or_default();
            title.load(text);
            title
                .text()
                .update_property(&[gtk::accessible::Property::Label(&name)]);
        }
        self.sketch
            .load(&chapter.sketch, &gettext("What happens here…"));
        self.name(&name, &counts);
    }

    /// Shows `section` of the chapter with this number on the card of a section.
    pub(super) fn show_section(&self, chapter: usize, section: &OutlineSection) {
        self.line.set(Line::Section(section.place));
        let counts = word_count(section.words);
        self.foot.set_label(&counts);
        let opening = if section.opening.is_empty() {
            let number = (section.place.index + 1).to_string();
            gettext("Section {number}").replace("{number}", &number)
        } else {
            quoted(&section.opening)
        };
        if let Head::Section(label) = &self.head {
            label.set_label(&opening);
        }
        let prompt = gettext("What happens in this section?");
        self.sketch.load(&section.sketch, &prompt);
        let name = chapter_label::section_name(chapter, section.place.index);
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

    /// Shows or hides the place to drop at `edge`.
    pub(super) fn mark_drop(&self, edge: Edge, shown: bool) {
        if shown {
            self.root.add_css_class(edge_class(edge));
        } else {
            self.root.remove_css_class(edge_class(edge));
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

    /// The picture of the card under the pointer.
    pub(super) fn picture(&self) -> gdk::Paintable {
        // The current image: a live one would show the card as it is while dragged.
        gtk::WidgetPaintable::new(Some(&self.root)).current_image()
    }
}
