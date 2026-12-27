//! The footnotes after the last line of a chapter (NOT-03), as on the continuous
//! page. The PDF has them at the foot of the page instead: here the pages are those of
//! the text being written, and a footnote must not move the lines above it.
//!
//! The list is no part of the text: the caret passes over it. It starts under the
//! last line and goes on over pages of its own when that page has no room left.

use std::ops::Range;

use gtk::prelude::*;
use gtk::{graphene, pango};
use stesura_core::manuscript::Footnote;

use super::typeset::{pixels, units, Typesetter};
use crate::ui::manuscript_view::gdk_colour;
use crate::ui::page_theme::{
    PageTheme, NOTE_BELOW_EM, NOTE_GAP_EM, NOTE_INDENT_EM, NOTE_LINE_EM, NOTE_RULE_ALPHA,
    NOTE_RULE_GAP_EM, NOTE_RULE_WIDTH,
};

/// The lines of one footnote that are on one page.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    row: usize,
    lines: Range<usize>,
    page: usize,
    /// Top of the first of `lines`, from that of the text of the page.
    y: i32,
}

/// Where the lines of footnotes of `rows` lines each go, from height `top` of page
/// `page`, and the page and the height of the rule over them.
///
/// A line that does not fit on what is left of its page starts the next one. The rule
/// goes with the first line.
fn flow(
    rows: &[usize],
    (mut page, top): (usize, i32),
    sizes: &Sizes,
) -> (Option<(usize, i32)>, Vec<Part>) {
    let mut parts: Vec<Part> = Vec::new();
    if rows.is_empty() {
        return (None, parts);
    }
    let mut rule = top + sizes.gap;
    if rule + sizes.rule_gap + sizes.line > sizes.body {
        page += 1;
        rule = 0;
    }
    let first = (page, rule);
    let mut y = rule + sizes.rule_gap;
    for (row, count) in rows.iter().enumerate() {
        for line in 0..*count {
            if y + sizes.line > sizes.body {
                page += 1;
                y = 0;
            }
            match parts.last_mut() {
                Some(part) if part.row == row && part.page == page => part.lines.end = line + 1,
                _ => parts.push(Part {
                    row,
                    lines: line..line + 1,
                    page,
                    y,
                }),
            }
            y += sizes.line;
        }
        y += sizes.below;
    }
    (Some(first), parts)
}

/// The vertical sizes of the list, in Pango units.
struct Sizes {
    /// Height of the text of a page.
    body: i32,
    /// From the last line of the text to the rule.
    gap: i32,
    /// From the rule to the first footnote.
    rule_gap: i32,
    line: i32,
    /// Under each footnote.
    below: i32,
}

/// A set footnote.
struct Row {
    footnote: usize,
    number: pango::Layout,
    words: pango::Layout,
}

/// The footnotes of one chapter, set.
pub(super) struct Endnotes {
    rows: Vec<Row>,
    parts: Vec<Part>,
    /// The page of the rule and its height on it.
    rule: Option<(usize, i32)>,
    line: i32,
}

impl Endnotes {
    /// Sets `footnotes` after a text that ends at height `text_end` of page `page`.
    pub(super) fn new(
        typesetter: &Typesetter,
        footnotes: &[Footnote],
        page: usize,
        text_end: i32,
    ) -> Self {
        let em = typesetter.em();
        let sizes = Sizes {
            body: typesetter.body(),
            gap: units(NOTE_GAP_EM * em),
            rule_gap: units(NOTE_RULE_GAP_EM * em),
            line: units(NOTE_LINE_EM * em),
            below: units(NOTE_BELOW_EM * em),
        };
        let rows: Vec<Row> = footnotes
            .iter()
            .map(|footnote| {
                let (number, words) = typesetter.footnote(footnote);
                Row {
                    footnote: footnote.number,
                    number,
                    words,
                }
            })
            .collect();
        let counts: Vec<usize> = rows
            .iter()
            .map(|row| usize::try_from(row.words.line_count()).unwrap_or(1))
            .collect();
        let (rule, parts) = flow(&counts, (page, text_end), &sizes);
        Self {
            rows,
            parts,
            rule,
            line: sizes.line,
        }
    }

    /// The last page that has a footnote.
    pub(super) fn end_page(&self) -> Option<usize> {
        self.parts.last().map(|part| part.page)
    }

    /// The number of the footnote at height `y` of `page`, in page units.
    pub(super) fn at(&self, page: usize, y: f64) -> Option<usize> {
        let y = units(y);
        let found = self.parts.iter().find(|part| {
            let height = self.line * i32::try_from(part.lines.len()).unwrap_or(0);
            part.page == page && (part.y..part.y + height).contains(&y)
        })?;
        Some(self.rows[found.row].footnote)
    }

    /// The numbers of the footnotes on `page` with the middle of their first line there,
    /// for the smoke.
    #[cfg(feature = "footnotes")]
    pub(super) fn on_page(&self, page: usize) -> Vec<(usize, f64)> {
        let own = self.parts.iter().filter(|part| part.page == page);
        own.map(|part| (self.rows[part.row].footnote, pixels(part.y + self.line / 2)))
            .collect()
    }

    /// Paints what is on `page`, from the top left of its text.
    pub(super) fn paint(
        &self,
        snapshot: &gtk::Snapshot,
        theme: &PageTheme,
        typesetter: &Typesetter,
        page: usize,
    ) {
        let width = typesetter.page().body_width();
        if let Some((_, y)) = self.rule.filter(|(own, _)| *own == page) {
            let mut colour = gdk_colour(theme.ornament);
            colour.set_alpha(NOTE_RULE_ALPHA as f32);
            let area =
                graphene::Rect::new(0.0, pixels(y) as f32, (width * NOTE_RULE_WIDTH) as f32, 1.0);
            snapshot.append_color(&colour, &area);
        }
        let indent = NOTE_INDENT_EM * typesetter.em();
        for part in self.parts.iter().filter(|part| part.page == page) {
            let row = &self.rows[part.row];
            let top = pixels(part.y);
            let height = pixels(self.line * i32::try_from(part.lines.len()).unwrap_or(0));
            let before = pixels(self.line * i32::try_from(part.lines.start).unwrap_or(0));
            // Lines of the footnote on other pages are cut away.
            snapshot.push_clip(&graphene::Rect::new(
                0.0,
                top as f32,
                width as f32,
                height as f32,
            ));
            snapshot.translate(&graphene::Point::new(0.0, (top - before) as f32));
            snapshot.append_layout(&row.number, &gdk_colour(theme.ornament));
            snapshot.translate(&graphene::Point::new(indent as f32, 0.0));
            snapshot.append_layout(&row.words, &gdk_colour(theme.ink));
            snapshot.translate(&graphene::Point::new(-indent as f32, (before - top) as f32));
            snapshot.pop();
        }
    }
}

/// Where the footnotes are on the pages, for the smoke.
#[cfg(feature = "footnotes")]
mod probe {
    use gtk::subclass::prelude::*;

    use super::NOTE_INDENT_EM;
    use crate::ui::paged::chapter::Spot;
    use crate::ui::paged::view::PagedView;

    impl PagedView {
        /// The numbers listed on each page of the book, for the smoke.
        pub(in crate::ui) fn footnotes_shown(&self) -> Vec<Vec<usize>> {
            self.sync();
            let mut pages = self.pages().borrow_mut();
            for chapter in 0..pages.chapter_count() {
                pages.set(chapter);
            }
            let listed = |page| {
                let own = pages.endnotes(page);
                let own = own.map(|(page, notes)| notes.on_page(page));
                own.into_iter().flatten().map(|own| own.0).collect()
            };
            (0..pages.page_count()).map(listed).collect()
        }

        /// The middle of footnote `number` of the first chapter in the widget: of its
        /// mark, or of its first line in the list. For the smoke.
        pub(in crate::ui) fn footnote_point(
            &self,
            number: usize,
            in_list: bool,
        ) -> Option<(f64, f64)> {
            let (left, top) = self.scroll_offset();
            let desk = self.imp().desk.get()?;
            if in_list {
                let pages = self.pages().borrow();
                let mut listed = (0..pages.page_count()).filter_map(|page| {
                    let (own, notes) = pages.endnotes(page)?;
                    let own = notes.on_page(own).into_iter().find(|own| own.0 == number)?;
                    Some((page, own.1))
                });
                let (page, y) = listed.next()?;
                let (x, from) = desk.body_origin(page);
                let along = 3.0 * NOTE_INDENT_EM * pages.typesetter().em();
                return Some((
                    x + along * desk.scale() - left,
                    from + y * desk.scale() - top,
                ));
            }
            let at = {
                let mut pages = self.pages().borrow_mut();
                let count = pages.len();
                let found = |at: &usize| pages.footnote_at(*at).is_some_and(|own| own.0 == number);
                (0..count).find(found)?
            };
            let place = |offset| Spot {
                offset,
                upstream: false,
            };
            let (from, to) = (self.area(place(at))?, self.area(place(at + 1))?);
            Some(((from.x + to.x) / 2.0, from.y + from.height / 2.0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: Sizes = Sizes {
        body: 100,
        gap: 10,
        rule_gap: 5,
        line: 10,
        below: 2,
    };

    fn part(row: usize, lines: Range<usize>, page: usize, y: i32) -> Part {
        Part {
            row,
            lines,
            page,
            y,
        }
    }

    #[test]
    fn the_footnotes_start_under_the_last_line() {
        let (rule, parts) = flow(&[1, 2], (3, 20), &SIZES);
        assert_eq!(rule, Some((3, 30)));
        assert_eq!(parts, [part(0, 0..1, 3, 35), part(1, 0..2, 3, 47)]);
    }

    #[test]
    fn a_page_without_room_leaves_the_rule_and_all_to_the_next() {
        let (rule, parts) = flow(&[1], (0, 76), &SIZES);
        assert_eq!(rule, Some((1, 0)));
        assert_eq!(parts, [part(0, 0..1, 1, 5)]);
    }

    #[test]
    fn a_long_footnote_goes_on_over_the_next_pages() {
        let (_, parts) = flow(&[13], (0, 60), &SIZES);
        assert_eq!(
            parts,
            [
                part(0, 0..2, 0, 75),
                part(0, 2..12, 1, 0),
                part(0, 12..13, 2, 0)
            ]
        );
    }

    #[test]
    fn a_chapter_without_footnotes_has_no_rule() {
        assert_eq!(flow(&[], (0, 20), &SIZES), (None, Vec::new()));
    }
}
