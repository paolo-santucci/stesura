//! Chapter head overlays (FR-20, FR-21, FR-22, FR-30).
//!
//! A chapter title is drawn by a `GtkLabel` that is an overlay child of the
//! manuscript text view, placed in the space above the first paragraph of its
//! chapter. The title is not part of the buffer text, so it can never move an
//! offset. The overlay is positioned in buffer coordinates, so scrolling moves
//! it with the text; only a change of layout (width, zoom, theme, a buffer
//! apply, a title change) or of the set of visible sheets calls
//! [`ChapterHeads::place`]. Nothing here runs on a frame tick.
//!
//! Each label exposes the accessible role `heading` at level 1. Its text is
//! [`super::chapter_label::heading`]: the number in words in small spaced capitals, and
//! the title under it when the chapter has one (mockup 01).
//!
//! A click or a tap on a head asks for the title of its chapter (TIT-02): the
//! head tells the listener of [`ChapterHeads::connect_clicked`] which chapter
//! and where it is, and knows nothing of what happens then. F2 is the same
//! command from the keyboard.
//!
//! The vertical rules are pure functions of the page tokens (bible 4.3
//! `type.chapter-head`, 4.4): the head sits `page.pad-top` plus 4 em below the
//! sheet top and the first paragraph starts 2 em below the head, `em` being the
//! body font size. The text layout reserves that space with [`head_reserve`], a
//! fixed height for the number and a one-line title: a title that wraps grows
//! into the reserved 2 em and, when long enough, over the first lines.

use super::chapter_label::Heading;
use super::page_theme::{Color, PageTheme};
use super::title_marks::{self, TitleMarks};
use gettextrs::gettext;
use gtk::prelude::*;
use gtk::{gdk, pango};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use uuid::Uuid;

/// Space above the chapter head, in em of the body font (bible 4.3).
pub(super) const HEAD_ABOVE_EM: f64 = 4.0;
/// Space between the head and the first paragraph, in em (bible 4.3).
pub(super) const HEAD_BELOW_EM: f64 = 2.0;
/// Size of the head relative to the body font (bible 4.3).
pub(super) const HEAD_SCALE: f64 = 1.6;
/// Size of the number above the title, relative to the body font (mockup 01).
const NUMBER_SCALE: f64 = 0.75;
/// Height of the number and the gap under it, in em.
const NUMBER_LINE_EM: f64 = 1.5;
/// Line height of the number that makes that height out of its font.
const NUMBER_LINE_HEIGHT: f64 = 1.6;
/// Space between the letters of the number, in em.
const NUMBER_SPACING_EM: f64 = 0.15;
/// Accessible heading level of a chapter head.
const HEADING_LEVEL: i32 = 1;

/// Top of the head, in the coordinates of `sheet_top`: `pad_top` plus 4 em
/// below the sheet top, all scaled by `zoom`.
pub(super) fn head_top(sheet_top: f64, pad_top: f64, em: f64, zoom: f64) -> f64 {
    sheet_top + (pad_top + HEAD_ABOVE_EM * em) * zoom
}

/// The height between `page.pad-top` and the first line of a chapter, at zoom
/// 1.0, for a body font of `em` pixels: 4 em above the head, the number, the
/// title line (`type.chapter-head` is 1.6 em) and 2 em below it. An untitled
/// chapter reserves the same space as a titled one (FR-20, FR-21, FR-22).
pub(super) fn head_reserve(em: f64) -> f64 {
    (HEAD_ABOVE_EM + NUMBER_LINE_EM + HEAD_SCALE + HEAD_BELOW_EM) * em
}

/// A label for the head of a chapter: a heading for assistive technologies, and a
/// name to click for the author.
pub(super) fn heading_label() -> gtk::Label {
    let label = gtk::Label::builder()
        .accessible_role(gtk::AccessibleRole::Heading)
        .justify(gtk::Justification::Center)
        .halign(gtk::Align::Start)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .xalign(0.5)
        .selectable(false)
        .tooltip_text(gettext("Rename chapter"))
        .build();
    label.set_cursor_from_name(Some("pointer"));
    label.update_property(&[gtk::accessible::Property::Level(HEADING_LEVEL)]);
    label
}

/// How a head is drawn, for a font of `em` pixels that the attributes do not name:
/// the title at 1.6 times its size, the number over it small and spaced.
pub(super) fn head_attributes(heading: &Heading, colour: Color, em: f64) -> pango::AttrList {
    let channel = |value: u8| u16::from(value) * 257;
    // The attributes of the number stop at its last byte; the title and
    // the line break before it take the head size.
    let number = heading.number.as_deref().unwrap_or_default();
    let number_end = u32::try_from(number.len()).unwrap_or(u32::MAX);
    let attributes = pango::AttrList::new();
    attributes.insert(pango::AttrColor::new_foreground(
        channel(colour.r),
        channel(colour.g),
        channel(colour.b),
    ));
    let spacing = NUMBER_SPACING_EM * em * f64::from(pango::SCALE);
    let number: [pango::Attribute; 4] = [
        pango::AttrFloat::new_scale(NUMBER_SCALE).into(),
        pango::AttrFloat::new_line_height(NUMBER_LINE_HEIGHT).into(),
        pango::AttrInt::new_letter_spacing(spacing.round() as i32).into(),
        pango::AttrInt::new_text_transform(pango::TextTransform::Uppercase).into(),
    ];
    for mut attribute in number {
        attribute.set_end_index(number_end);
        attributes.insert(attribute);
    }
    let mut title = pango::AttrFloat::new_scale(HEAD_SCALE);
    title.set_start_index(number_end);
    attributes.insert(title);
    attributes
}

/// Where one head goes, in buffer coordinates at the current zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placement {
    pub(super) chapter: Uuid,
    /// Left edge of the text column of the sheet.
    pub(super) x: f64,
    /// Width of the text column; long titles wrap inside it (EC-42).
    pub(super) width: f64,
    /// Top of the sheet of the chapter.
    pub(super) sheet_top: f64,
}

/// Where a head is parked while its sheet is not measured: far above the
/// text, so nothing of it is drawn. It stays a visible widget, because a label
/// that is not visible has no heading in the accessibility tree (FR-30).
const PARKED_Y: i32 = -10_000;

/// Told of a click on a head: its chapter and its area in the text view.
pub(super) type HeadClicked = Rc<dyn Fn(Uuid, gdk::Rectangle)>;

/// The overlay label of a head, and the chapter it stands for now. A label is
/// used again for another chapter, so its click reads the chapter when it comes.
struct HeadLabel {
    label: gtk::Label,
    chapter: Rc<Cell<Uuid>>,
}

struct Head {
    chapter: Uuid,
    heading: Heading,
    label: HeadLabel,
    /// The overlay position last given to the view, to move it only on change.
    at: (i32, i32),
}

/// The head overlays of one text view, in chapter order.
///
/// GTK cannot take an overlay child out of a text view: `gtk_text_view_remove`
/// logs "is not a child" and keeps it, and `unparent` leaves the view's overlay
/// layer pointing at a widget with no parent, which then fails its next
/// snapshot. A head whose chapter is gone is therefore hidden and parked in
/// `spare`, and the next chapter that needs a head takes it back.
pub(super) struct ChapterHeads {
    view: gtk::TextView,
    heads: Vec<Head>,
    /// Hidden overlay labels waiting for a chapter; see the type's note.
    spare: Vec<HeadLabel>,
    /// The listener of the clicks, shared with the gesture of every label.
    clicked: Rc<RefCell<Option<HeadClicked>>>,
    theme: PageTheme,
    ink: Color,
    zoom: f64,
    /// The hits of a search in the titles.
    marks: TitleMarks,
}

impl ChapterHeads {
    /// Heads for `view`, none yet. `ink_muted` is `page.ink-muted`.
    pub(super) fn new(view: &gtk::TextView, theme: &PageTheme) -> Self {
        Self {
            view: view.clone(),
            heads: Vec::new(),
            spare: Vec::new(),
            clicked: Rc::default(),
            theme: *theme,
            ink: theme.ink_muted,
            zoom: 1.0,
            marks: TitleMarks::new(),
        }
    }

    /// Calls `listener` when a head is clicked. One listener: a later one
    /// replaces it.
    pub(super) fn connect_clicked(&self, listener: impl Fn(Uuid, gdk::Rectangle) + 'static) {
        self.clicked.replace(Some(Rc::new(listener)));
    }

    /// The listener of the clicks, if there is one.
    pub(super) fn clicked(&self) -> Option<HeadClicked> {
        self.clicked.borrow().clone()
    }

    /// Makes the overlays match `chapters`, in order: removes the heads of
    /// chapters that are gone, adds the new ones and updates the headings. Call `place` afterwards.
    ///
    /// This runs after every key. A head that reads as before is not touched:
    /// giving a label its text or its attributes again, even the same ones,
    /// drops its measured size, and the view then measures the heads of the
    /// whole book in the next frame (NFR-01).
    pub(super) fn set_titles(&mut self, chapters: &[(Uuid, Heading)]) {
        let mut next = Vec::with_capacity(chapters.len());
        // Walk the new chapter list once; reuse the label of a known id so a
        // rename does not recreate the widget, and build one for a new id.
        for (chapter, heading) in chapters {
            let known = self.heads.iter().position(|head| head.chapter == *chapter);
            let (label, at) = match known.map(|index| self.heads.remove(index)) {
                Some(head) if head.heading == *heading => {
                    next.push(head);
                    continue;
                }
                Some(head) => (head.label, head.at),
                None => match self.spare.pop() {
                    Some(label) => {
                        // A new label is parked until `place`; so is a reused one.
                        self.view.move_overlay(&label.label, 0, PARKED_Y);
                        (label, (0, PARKED_Y))
                    }
                    None => {
                        let label = self.new_label(*chapter);
                        self.view.add_overlay(&label.label, 0, PARKED_Y);
                        (label, (0, PARKED_Y))
                    }
                },
            };
            label.chapter.set(*chapter);
            // A page without a heading has none for a screen reader either.
            label.label.set_visible(!heading.is_empty());
            label.label.set_label(&heading.text());
            label
                .label
                .update_property(&[gtk::accessible::Property::Label(&heading.spoken())]);
            let head = Head {
                chapter: *chapter,
                heading: heading.clone(),
                label,
                at,
            };
            self.apply_style(&head);
            next.push(head);
        }
        // What is left in `self.heads` belongs to removed chapters: park the
        // labels, hidden and empty, for the next chapter that needs one.
        for gone in self.heads.drain(..) {
            gone.label.label.set_visible(false);
            gone.label.label.set_label("");
            self.spare.push(gone.label);
        }
        self.heads = next;
    }

    /// Sets the zoom and the colour used by every head and restyles them, when
    /// either differs from the current look.
    pub(super) fn set_look(&mut self, theme: &PageTheme, ink: Color, zoom: f64) {
        if self.theme == *theme && self.ink == ink && self.zoom == zoom {
            return;
        }
        self.theme = *theme;
        self.ink = ink;
        self.zoom = zoom;
        for head in &self.heads {
            self.apply_style(head);
        }
    }

    /// Shows the hits of a search in the titles. A head whose hits stay the same is
    /// not touched, for the reason [`ChapterHeads::set_titles`] gives.
    pub(super) fn set_marks(&mut self, marks: &TitleMarks) {
        let before = std::mem::replace(&mut self.marks, marks.clone());
        for head in &self.heads {
            if before.get(&head.chapter) != self.marks.get(&head.chapter) {
                self.apply_style(head);
            }
        }
    }

    /// Positions the heads named in `placements` and gives each its column
    /// width. `pad_top` and `em` are the unzoomed page token and body font
    /// size. A head without a placement (a chapter that is not measured, off
    /// screen) is parked out of sight, still a visible widget (see
    /// [`PARKED_Y`]). The view is asked to move a head only when its position
    /// changed, so a scroll that shows the same sheets costs nothing.
    pub(super) fn place(&mut self, placements: &[Placement], pad_top: f64, em: f64) {
        let mut moved = false;
        for head in &mut self.heads {
            let target = match placements.iter().find(|p| p.chapter == head.chapter) {
                Some(placement) => {
                    head.label
                        .label
                        .set_width_request(placement.width.round() as i32);
                    let top = head_top(placement.sheet_top, pad_top, em, self.zoom);
                    (placement.x.round() as i32, top.round() as i32)
                }
                None => (0, PARKED_Y),
            };
            if head.at != target {
                self.view
                    .move_overlay(&head.label.label, target.0, target.1);
                head.at = target;
                moved = true;
            }
        }
        // The view allocates its overlay children with its own allocation: a
        // moved child is placed only if the view lays out again.
        if moved {
            self.view.queue_resize();
        }
    }

    /// A label for `chapter`, with the click that reports it.
    fn new_label(&self, chapter: Uuid) -> HeadLabel {
        let label = heading_label();
        let chapter = Rc::new(Cell::new(chapter));
        let click = gtk::GestureClick::new();
        click.connect_pressed(|click, _, _, _| {
            // The text view would move the caret to the first line of the chapter.
            click.set_state(gtk::EventSequenceState::Claimed);
        });
        click.connect_released({
            let (chapter, clicked) = (chapter.clone(), self.clicked.clone());
            let view = self.view.downgrade();
            move |click, _, x, y| {
                let (Some(label), Some(view)) = (click.widget(), view.upgrade()) else {
                    return;
                };
                // Released outside: the author changed their mind.
                if !label.contains(x, y) {
                    return;
                }
                let Some(area) = label.compute_bounds(&view) else {
                    return;
                };
                let area = gdk::Rectangle::new(
                    area.x() as i32,
                    area.y() as i32,
                    area.width() as i32,
                    area.height() as i32,
                );
                if let Some(clicked) = clicked.borrow().as_ref() {
                    clicked(chapter.get(), area);
                }
            }
        });
        label.add_controller(click);
        HeadLabel { label, chapter }
    }

    /// Applies `type.chapter-head` to the label of `head`: the title at 1.6 times the
    /// body size, the number small and spaced, both in the colour of the look, with
    /// the heading level. The label inherits the zoomed
    /// body font from the text view, so the zoom is not applied here again.
    fn apply_style(&self, head: &Head) {
        let em = self.theme.body_px * self.zoom;
        let attributes = head_attributes(&head.heading, self.ink, em);
        if let Some(marks) = self.marks.get(&head.chapter) {
            title_marks::add_to(&attributes, &head.heading, marks, &self.theme);
        }
        head.label.label.set_attributes(Some(&attributes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EM: f64 = 17.0;

    #[test]
    fn head_top_is_pad_top_plus_four_em_below_the_sheet_top() {
        assert_eq!(head_top(100.0, 70.0, EM, 1.0), 100.0 + 70.0 + 68.0);
    }

    #[test]
    fn head_top_scales_with_zoom() {
        assert_eq!(head_top(0.0, 70.0, EM, 2.0), 2.0 * (70.0 + 68.0));
    }

    #[test]
    fn the_reserve_is_four_em_the_number_the_title_line_and_two_em() {
        assert_eq!(head_reserve(EM), 68.0 + 1.5 * EM + 1.6 * EM + 34.0);
    }

    #[test]
    fn the_reserve_scales_with_the_body_size() {
        assert_eq!(head_reserve(2.0 * EM), 2.0 * head_reserve(EM));
    }

    #[test]
    fn the_first_line_starts_after_the_head_and_its_two_em() {
        // The head top is pad-top plus 4 em below the sheet top, so the reserve
        // leaves the head line and 2 em between the head and the first line.
        let head_line = (NUMBER_LINE_EM + HEAD_SCALE) * EM;
        assert_eq!(
            head_top(0.0, 70.0, EM, 1.0) + head_line + HEAD_BELOW_EM * EM,
            70.0 + head_reserve(EM)
        );
    }
}
