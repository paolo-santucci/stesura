//! One card: a chapter or a section (bible 6.5, mockup 15).
//!
//! The heads are those of NEO. A chapter has its number and its words over a rule,
//! and its title under them only when it has one. A section has its letter alone;
//! its words are counted in the foot, and its first ones stand in the body until it
//! has a sketch.
//!
//! At rest a card is one thing: a click opens it to write on, and any part of it
//! can be dragged. Only an open card gives its fields to the pointer.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gettextrs::{gettext, ngettext, pgettext};
use gtk::prelude::*;
use gtk::{graphene, pango};
use stesura_core::manuscript::{OutlineChapter, OutlineSection};
use stesura_core::page_kind::PageRole;
use stesura_core::screenplay::counts::Eighths;

use super::geometry::BoardKind;
use crate::ui::chapter_label;
use crate::ui::outline_list::{
    chapter_prompt, scene_length, scene_note_prompt, scene_prompt, section_prompt, word_count,
};
use crate::ui::sketch_field::SketchField;
use crate::ui::structure_edit::Line;
use crate::ui::structure_face::Menus;
use crate::ui::title_field::TitleField;

/// Space between the parts of the head.
const HEAD_GAP: i32 = 8;
/// Space between the buttons of an open card.
const TOOL_GAP: i32 = 6;
/// Size of the icon of a selected card: the head keeps its height.
const SELECT_MARK: i32 = 12;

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
    /// The number and the heading of a scene on a band, and who speaks under it.
    Scene {
        /// Stands before the heading while nobody writes in it.
        number: Rc<RefCell<String>>,
        title: TitleField,
        heading: gtk::Overlay,
        cast: gtk::Label,
    },
}

pub(super) struct Card {
    line: Cell<Line>,
    root: gtk::Box,
    head: Head,
    sketch: SketchField,
    foot: gtk::Label,
    /// The buttons, there while the card is open.
    tools: gtk::Box,
    /// Shows that the card is selected.
    check: gtk::Image,
    text_button: gtk::Button,
    section_button: gtk::Button,
}

/// The icon that tells a selected card from one with the focus, in its head.
pub(super) fn select_mark() -> gtk::Image {
    let mark = gtk::Image::builder()
        .icon_name("object-select-symbolic")
        .pixel_size(SELECT_MARK)
        .halign(gtk::Align::End)
        .hexpand(true)
        .visible(false)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    mark.add_css_class("card-check");
    mark
}

/// Shows or hides that the card `root` with `mark` is selected.
pub(super) fn show_selected(root: &gtk::Box, mark: &gtk::Image, selected: bool) {
    mark.set_visible(selected);
    if selected {
        root.add_css_class("selected");
    } else {
        root.remove_css_class("selected");
    }
    root.update_state(&[gtk::accessible::State::Selected(Some(selected))]);
}

/// Shows or hides that the card `root` is lifted from its place to be dragged.
pub(super) fn show_dragged(root: &gtk::Box, dragged: bool) {
    if dragged {
        root.add_css_class("dragged");
    } else {
        root.remove_css_class("dragged");
    }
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
/// place on as many lines as it needs: a field of one line cuts a long one. The whole
/// title comes after `before`, which is read when the title is shown.
fn wrapped(field: &gtk::Text, before: Rc<RefCell<String>>) -> gtk::Overlay {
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
            let shown = format!("{}{title}", before.borrow());
            whole.set_label(if title.is_empty() { " " } else { &shown });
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

/// The head of a scene: the heading on `band`, and who speaks under it in `root`.
fn scene_head(root: &gtk::Box, band: &gtk::Box, menus: &Menus, composing: &Rc<Cell<bool>>) -> Head {
    let title = TitleField::new(composing);
    title.text().set_extra_menu(Some(&menus.section));
    let number = Rc::new(RefCell::new(String::new()));
    let heading = wrapped(title.text(), number.clone());
    let cast = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(pango::EllipsizeMode::End)
        .build();
    cast.add_css_class("card-cast");
    band.append(&heading);
    root.append(&cast);
    Head::Scene {
        number,
        title,
        heading,
        cast,
    }
}

impl Card {
    pub(super) fn new(
        line: Line,
        kind: BoardKind,
        menus: &Menus,
        composing: &Rc<Cell<bool>>,
    ) -> Self {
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
                let heading = wrapped(title.text(), Rc::default());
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
            Line::Section(_) if kind == BoardKind::Scenes => {
                root.add_css_class("scene");
                (scene_head(&root, &bar, menus, composing), &menus.section)
            }
            Line::Section(_) => {
                let letter = gtk::Label::new(None);
                letter.add_css_class("section-letter");
                bar.append(&letter);
                (Head::Section(letter), &menus.section)
            }
        };
        let check = select_mark();
        // The words of a chapter and the heading of a scene keep their part of the head.
        check.set_hexpand(matches!(head, Head::Section(_)));
        bar.append(&check);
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
        let section_button = tool(&match kind {
            BoardKind::Chapters => pgettext("button", "_New Section"),
            BoardKind::Scenes => pgettext("button", "_New Scene"),
        });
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
            check,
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
        if let Head::Chapter { heading, .. } | Head::Scene { heading, .. } = &self.head {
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

    /// Whether the author who comes to the card writes in its title: in that of a chapter
    /// when it has one or, `writing`, can have one, and in a heading that is still blank.
    pub(super) fn starts_in_title(&self, writing: bool) -> bool {
        match self.head {
            // A card at rest has no place for a title that is not there.
            Head::Chapter { .. } => writing || self.has_title(),
            Head::Scene { .. } => !self.has_title(),
            Head::Section(_) => false,
        }
    }

    /// Takes the focus to the title of a chapter, also when it has none yet, or to the
    /// heading of a scene.
    pub(super) fn focus_title(&self) {
        if let Some(title) = self.title() {
            self.show_heading(true);
            title.focus();
        }
    }

    /// Takes the focus to the field at this point of the card at rest: the title of
    /// a chapter when it is there, the sketch otherwise.
    pub(super) fn focus_at(&self, x: f64, y: f64) {
        if let Head::Chapter { heading, .. } | Head::Scene { heading, .. } = &self.head {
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
            Head::Chapter { title, .. } | Head::Scene { title, .. } => Some(title),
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

    /// Shows `scene`, which is as long as `length`, on the card of a scene.
    pub(super) fn show_scene(&self, scene: &OutlineSection, length: Eighths) {
        self.line.set(Line::Section(scene.place));
        let length = scene_length(length);
        self.foot.set_label(&length);
        let name = chapter_label::scene_name(scene.ordinal);
        let head = scene.scene.clone().unwrap_or_default();
        if let Head::Scene {
            number,
            title,
            cast,
            ..
        } = &self.head
        {
            let before = format!("{}. ", scene.ordinal + 1);
            title.set_prompt(&format!("{before}{}", scene_prompt()));
            number.replace(before);
            title.load(&head.heading);
            // The number can be another one while the heading is the same.
            title.text().notify("text");
            title
                .text()
                .update_property(&[gtk::accessible::Property::Label(&name)]);
            cast.set_label(&head.cast.join(", "));
            cast.set_visible(!head.cast.is_empty());
        }
        self.sketch.load(&scene.sketch, &scene_note_prompt(scene));
        self.name(&name, &length);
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

    /// Shows whether the card is selected and whether it is lifted to be dragged.
    pub(super) fn show_state(&self, selected: bool, dragged: bool) {
        show_selected(&self.root, &self.check, selected);
        show_dragged(&self.root, dragged);
    }
}
