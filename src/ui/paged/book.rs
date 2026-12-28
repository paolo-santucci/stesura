//! The pages of the whole book: which chapter is where, and the lines a caret
//! moves through.
//!
//! Setting a long book in lines takes seconds, so only the chapters that are
//! asked for are set; the others count the pages they had, or a number guessed
//! from their length, until [`BookPages::measure_next`] reaches them. A chapter
//! starts on a page of its own, so the pages of one never depend on another.
//!
//! Offsets are those of the shared text: characters from the start of the book,
//! with one line break between two chapters.

use std::ops::Range;
use std::sync::Arc;

use stesura_core::manuscript::{
    ChapterDocument, Footnote, FootnoteIndex, FootnoteWords, Manuscript, PageSketch,
};
use stesura_core::screenplay::layout::{Remark, ScriptPages};
use uuid::Uuid;

use super::chapter::{log_refusal, ChapterPages, Piece, Place, Spot};
use super::display::{paragraphs, Chip, Preedit, Sketch};
use super::footnotes::Endnotes;
use super::geometry::PageSize;
use super::sketches::NamedSketch;
use super::typeset::Typesetter;
use crate::ui::chapter_label::{heading, section_name, sketch_name, Heading};
use crate::ui::page_stand_in::{stand_ins, StandIn};
use crate::ui::page_theme::PageTheme;

/// Characters on a page of prose, to guess the pages of a chapter not set yet.
const PAGE_CHARACTERS: usize = 1500;

/// One chapter of the book.
struct Slot {
    document: Arc<ChapterDocument>,
    heading: Heading,
    /// Characters, with the line break after the chapter.
    len: usize,
    /// The words of an input method in it.
    preedit: Option<Preedit>,
    /// The sketches of its sections that stand on the page.
    sketches: Vec<PageSketch>,
    /// The words in the place of the text, while the page has none.
    stand_in: Option<StandIn>,
    /// Its footnotes, with their numbers in the book.
    footnotes: Vec<Footnote>,
    pages: Option<ChapterPages>,
    /// `pages` are those of an older text.
    stale: bool,
    /// Pages counted when it was last set.
    counted: Option<usize>,
}

impl Slot {
    fn page_count(&self) -> usize {
        self.counted
            .unwrap_or_else(|| self.len.div_ceil(PAGE_CHARACTERS))
            .max(1)
    }
}

/// Where a caret goes and how it got there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LineStep {
    /// So many lines down, or up for a negative number.
    Lines(i32),
    /// So many pages, at the same height.
    Pages(i32),
}

/// The pages of the open book.
pub(super) struct BookPages {
    typesetter: Typesetter,
    book: Option<Manuscript>,
    slots: Vec<Slot>,
    footnotes: FootnoteIndex,
    /// The first character of each chapter, and the end of the text plus one.
    starts: Vec<usize>,
    /// The first page of each chapter, and the number of pages.
    first_pages: Vec<usize>,
}

impl BookPages {
    /// No pages yet, set by `typesetter` later.
    pub(super) fn new(typesetter: Typesetter) -> Self {
        Self {
            typesetter,
            book: None,
            slots: Vec::new(),
            footnotes: FootnoteIndex::default(),
            starts: vec![0],
            first_pages: vec![0],
        }
    }

    pub(super) fn typesetter(&self) -> &Typesetter {
        &self.typesetter
    }

    /// Takes the text of `book`, with `preedit` shown at its offset in the book.
    /// Chapters that did not change keep their pages. Returns whether any did.
    pub(super) fn update(&mut self, book: Manuscript, preedit: Option<&Preedit>) -> bool {
        let set = self.book.as_ref().map(Manuscript::alignment);
        // Every paragraph that has no alignment of its own stands anew.
        let is_realigned = set.is_some_and(|set| set != book.alignment());
        let mut old: Vec<Option<Slot>> = self.slots.drain(..).map(Some).collect();
        let mut changed = old.len() != book.chapters().len();
        let pages = book.chapters().iter().zip(book.page_roles());
        for (index, (document, role)) in pages.enumerate() {
            // The chapters keep their order but for the one that moved, so the
            // search almost always ends at once.
            let same = |slot: &Option<Slot>| {
                slot.as_ref()
                    .is_some_and(|slot| slot.document.id() == document.id())
            };
            let found = match old.get(index) {
                Some(slot) if same(slot) => Some(index),
                _ => old.iter().position(same),
            };
            let heading = heading(role, document.title());
            let slot = match found.and_then(|place| old[place].take()) {
                Some(mut slot) => {
                    if !Arc::ptr_eq(&slot.document, document) {
                        slot.document = document.clone();
                        slot.len = chapter_len(&book, document.id());
                        slot.stale = true;
                    }
                    slot.stale |= is_realigned;
                    if slot.heading != heading {
                        slot.heading = heading;
                        slot.stale = true;
                    }
                    changed |= found != Some(index);
                    slot
                }
                None => {
                    changed = true;
                    Slot {
                        len: chapter_len(&book, document.id()),
                        document: document.clone(),
                        heading,
                        preedit: None,
                        sketches: Vec::new(),
                        stand_in: None,
                        footnotes: Vec::new(),
                        pages: None,
                        stale: true,
                        counted: None,
                    }
                }
            };
            changed |= slot.stale;
            self.slots.push(slot);
        }
        self.starts.clear();
        self.starts.push(0);
        let mut at = 0;
        for slot in &self.slots {
            at += slot.len;
            self.starts.push(at);
        }
        // A screenplay has the notes of its scenes on their cards alone: on the page
        // they would move its lines.
        if self.typesetter.script().is_none() {
            changed |= self.take_sketches(book.page_sketches());
            changed |= self.take_stand_ins(stand_ins(&book));
        }
        self.footnotes.follow(&book);
        changed |= self.take_footnotes(self.footnotes.footnotes());
        self.book = Some(book);
        changed |= self.compose(preedit);
        self.renumber();
        changed
    }

    /// Gives each chapter its part of `sketches`, which are in reading order.
    fn take_sketches(&mut self, sketches: Vec<PageSketch>) -> bool {
        let mut sketches = sketches.into_iter().peekable();
        let mut changed = false;
        for slot in &mut self.slots {
            let chapter = slot.document.id();
            let mut own = Vec::new();
            while let Some(sketch) = sketches.next_if(|next| next.chapter == chapter) {
                own.push(sketch);
            }
            if slot.sketches != own {
                slot.sketches = own;
                slot.stale = true;
                changed = true;
            }
        }
        changed
    }

    /// Gives each page its words of `stand_ins`, which are in reading order.
    fn take_stand_ins(&mut self, stand_ins: Vec<StandIn>) -> bool {
        let mut stand_ins = stand_ins.into_iter().peekable();
        let mut changed = false;
        for slot in &mut self.slots {
            let own = stand_ins.next_if(|next| next.page == slot.document.id());
            if slot.stand_in != own {
                slot.stand_in = own;
                slot.stale = true;
                changed = true;
            }
        }
        changed
    }

    /// Gives each chapter its part of `footnotes`, which are in reading order. A
    /// footnote before a chapter changes the numbers in it.
    fn take_footnotes(&mut self, footnotes: Vec<Footnote>) -> bool {
        let mut footnotes = footnotes.into_iter().peekable();
        let mut changed = false;
        for slot in &mut self.slots {
            let chapter = slot.document.id();
            let mut own = Vec::new();
            while let Some(footnote) = footnotes.next_if(|next| next.at.chapter == chapter) {
                own.push(footnote);
            }
            if slot.footnotes != own {
                slot.footnotes = own;
                slot.stale = true;
                changed = true;
            }
        }
        changed
    }

    /// The footnote whose number is shown at `offset`, as its number and its words.
    pub(super) fn footnote_at(&mut self, offset: usize) -> Option<(usize, FootnoteWords)> {
        if offset >= self.len() {
            return None;
        }
        let (chapter, at) = self.locate(offset);
        let number = self.pages_of(chapter)?.numeral_at(at)?;
        let own = self.slots[chapter].footnotes.iter();
        let found = own.into_iter().find(|own| own.number == number)?;
        Some((number, found.words.clone()))
    }

    /// The number of the footnote in the list under a point of `page`, in page units
    /// from the top left of its text.
    pub(super) fn endnote_at(&self, page: usize, x: f64, y: f64) -> Option<usize> {
        let width = self.typesetter.page().body_width();
        let inside = (0.0..=width).contains(&x);
        let (own, pages) = self.chapter_pages(page)?;
        pages.endnotes().at(own, y).filter(|_| inside)
    }

    /// The footnotes listed on `page`, once its chapter is set.
    pub(super) fn endnotes(&self, page: usize) -> Option<(usize, &Endnotes)> {
        let (own, pages) = self.chapter_pages(page)?;
        Some((own, pages.endnotes()))
    }

    /// The chapter of `page` once it is set, and the page counted from its first.
    fn chapter_pages(&self, page: usize) -> Option<(usize, &ChapterPages)> {
        let chapter = self.chapter_of_page(page);
        let pages = self.slots.get(chapter)?.pages.as_ref()?;
        Some((page - self.first_page(chapter), pages))
    }

    /// Every sketch of the book that stands on the page, in reading order.
    pub(super) fn named_sketches(&self) -> Vec<NamedSketch> {
        let mut found = Vec::new();
        for slot in &self.slots {
            found.extend(slot.stand_in.iter().map(|own| NamedSketch {
                sketch: Sketch::from(own),
                name: own.name.clone(),
            }));
            if slot.sketches.is_empty() {
                continue;
            }
            // A sketch on the page is that of a chapter of the book.
            let book = self.book.as_ref();
            let Some(outline) = book.and_then(|book| book.outline_of(slot.document.id())) else {
                continue;
            };
            for sketch in &slot.sketches {
                let section = outline
                    .section_at(sketch.start)
                    .map_or(0, |section| section.ordinal);
                found.push(NamedSketch {
                    sketch: Sketch::from(sketch),
                    name: sketch_name(&section_name(outline.role, section)),
                });
            }
        }
        found
    }

    /// The sketches of the chapters that are set, with their page in the book and
    /// their top on it.
    pub(super) fn sketch_places(&self) -> Vec<(&Sketch, usize, f64)> {
        let mut found = Vec::new();
        for (index, slot) in self.slots.iter().enumerate() {
            let first = self.first_page(index);
            let own = slot.pages.iter().flat_map(ChapterPages::sketches);
            found.extend(own.map(|(sketch, page, top)| (sketch, first + page, top)));
        }
        found
    }

    /// Shows the words of an input method where they belong now, and only there.
    fn compose(&mut self, preedit: Option<&Preedit>) -> bool {
        let place = preedit.map(|preedit| {
            let (chapter, at) = self.locate(preedit.at);
            let own = Preedit {
                at,
                ..preedit.clone()
            };
            (chapter, own)
        });
        let mut changed = false;
        for (index, slot) in self.slots.iter_mut().enumerate() {
            let own = place
                .as_ref()
                .filter(|(chapter, _)| *chapter == index)
                .map(|(_, preedit)| preedit);
            if slot.preedit.as_ref() != own {
                slot.preedit = own.cloned();
                slot.stale = true;
                changed = true;
            }
        }
        changed
    }

    /// Sets the text again in the colours and sizes of `theme`, on sheets of the size
    /// of `page`: every line is let go.
    pub(super) fn set_look(&mut self, theme: PageTheme, page: PageSize) {
        self.typesetter.set_look(theme, page);
        for slot in &mut self.slots {
            slot.pages = None;
            slot.stale = true;
        }
    }

    fn renumber(&mut self) {
        self.first_pages.clear();
        let mut page = 0;
        for slot in &self.slots {
            self.first_pages.push(page);
            page += slot.page_count();
        }
        self.first_pages.push(page);
    }

    /// Characters of the text.
    pub(super) fn len(&self) -> usize {
        self.starts.last().map_or(0, |end| end.saturating_sub(1))
    }

    /// The chapters of the book.
    pub(super) fn chapter_count(&self) -> usize {
        self.slots.len()
    }

    /// The identity of chapter `index` and its heading.
    pub(super) fn chapter(&self, index: usize) -> Option<(Uuid, &Heading)> {
        let slot = self.slots.get(index)?;
        Some((slot.document.id(), &slot.heading))
    }

    /// The first page of chapter `index`.
    pub(super) fn first_page(&self, index: usize) -> usize {
        self.first_pages[index.min(self.first_pages.len() - 1)]
    }

    /// Pages of the book, as far as they are known.
    pub(super) fn page_count(&self) -> usize {
        self.first_pages.last().copied().unwrap_or(0).max(1)
    }

    /// The chapter of the character at `offset`, and its place in the chapter.
    pub(super) fn locate(&self, offset: usize) -> (usize, usize) {
        let offset = offset.min(self.len());
        let chapter = self.starts[..self.slots.len()]
            .partition_point(|start| *start <= offset)
            .saturating_sub(1);
        (chapter, offset - self.starts[chapter])
    }

    /// The chapter of `page`.
    pub(super) fn chapter_of_page(&self, page: usize) -> usize {
        self.first_pages[..self.slots.len()]
            .partition_point(|first| *first <= page)
            .saturating_sub(1)
    }

    /// The number of `page`, once every chapter before it was counted.
    pub(super) fn number_of(&self, page: usize) -> Option<usize> {
        if let Some((own, script)) = self.script_of(page) {
            // The first page of a screenplay has no number on it.
            return script.number_of(own).filter(|number| *number > 1);
        }
        let chapter = self.chapter_of_page(page);
        self.slots[..chapter]
            .iter()
            .all(|slot| slot.counted.is_some())
            .then_some(page + 1)
    }

    /// The screenplay that `page` is one of, once it is set, and the page counted from
    /// its first.
    fn script_of(&self, page: usize) -> Option<(usize, &ScriptPages)> {
        let (own, pages) = self.chapter_pages(page)?;
        Some((own, pages.script()?))
    }

    /// The number of the page of the caret at `spot` in a screenplay, `None` on the title
    /// page, and how many there are.
    pub(super) fn script_place(&mut self, spot: Spot) -> Option<(Option<usize>, usize)> {
        let page = self.place(spot)?.page;
        let (own, script) = self.script_of(page)?;
        Some((script.number_of(own), script.page_count()))
    }

    /// The words on `page` that are not in the text of the screenplay.
    pub(super) fn remarks(&self, page: usize) -> Vec<&Remark> {
        let pages = self.chapter_pages(page);
        pages.map_or_else(Vec::new, |(own, pages)| pages.remarks(own).collect())
    }

    /// Sets chapter `index` in pages, if it is not. Returns whether the number of
    /// its pages changed, which moves the chapters after it.
    pub(super) fn set(&mut self, index: usize) -> bool {
        let (Some(book), Some(slot)) = (&self.book, self.slots.get_mut(index)) else {
            return false;
        };
        if !slot.stale && slot.pages.is_some() {
            return false;
        }
        // The chapter is one of the same book.
        let Ok(layout) = book.chapter_layout(slot.document.id()) else {
            return false;
        };
        let before = slot.page_count();
        let head = self.typesetter.head_space(&slot.heading);
        let text = paragraphs(
            &layout,
            slot.preedit.as_ref(),
            &slot.sketches,
            slot.stand_in.as_ref(),
            &slot.footnotes,
        );
        let old = slot.pages.take();
        if let Some(style) = self.typesetter.script() {
            let pages = ChapterPages::typed(&self.typesetter, text, style, old);
            slot.counted = Some(pages.page_count());
            slot.pages = Some(pages);
            slot.stale = false;
            let moved = slot.page_count() != before;
            if moved {
                self.renumber();
            }
            return moved;
        }
        match ChapterPages::new(&self.typesetter, text, head, &slot.footnotes, old) {
            Ok(pages) => {
                slot.counted = Some(pages.page_count());
                slot.pages = Some(pages);
            }
            Err(error) => {
                log_refusal(error);
                slot.counted = Some(1);
            }
        }
        slot.stale = false;
        let moved = slot.page_count() != before;
        if moved {
            self.renumber();
        }
        moved
    }

    /// Counts the pages of the first chapter never counted, or changed since.
    /// `None` when there is none left; otherwise whether pages moved.
    pub(super) fn measure_next(&mut self) -> Option<bool> {
        let next = self
            .slots
            .iter()
            .position(|slot| slot.counted.is_none() || slot.stale)?;
        Some(self.set(next))
    }

    /// Whether the pages of every chapter are known.
    pub(super) fn is_counted(&self) -> bool {
        let counted = |slot: &Slot| slot.counted.is_some() && !slot.stale;
        self.slots.iter().all(counted)
    }

    /// Lets go the lines of the chapters outside `range`; their pages stay counted.
    pub(super) fn keep_only(&mut self, range: &Range<usize>) {
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if !range.contains(&index) {
                slot.pages = None;
            }
        }
    }

    fn pages_of(&mut self, chapter: usize) -> Option<&ChapterPages> {
        self.set(chapter);
        self.slots.get(chapter)?.pages.as_ref()
    }

    /// Where the caret at `spot` is; the page is counted from the first of the
    /// book.
    pub(super) fn place(&mut self, spot: Spot) -> Option<Place> {
        let (chapter, at) = self.locate(spot.offset);
        let place = self.pages_of(chapter)?.place(at, spot.upstream);
        Some(Place {
            page: self.first_page(chapter) + place.page,
            ..place
        })
    }

    /// The place for the caret nearest to a point of `page`, in page units from the
    /// top left of its text.
    pub(super) fn spot_at(&mut self, page: usize, x: f64, y: f64) -> Option<Spot> {
        let chapter = self.chapter_of_page(page);
        let own = page - self.first_page(chapter);
        let pages = self.pages_of(chapter)?;
        let spot = pages.spot_in(pages.line_near(own, x, y), x);
        Some(self.in_book(chapter, spot))
    }

    /// `spot` of `chapter`, counted from the start of the book.
    fn in_book(&self, chapter: usize, spot: Spot) -> Spot {
        Spot {
            offset: self.starts[chapter] + spot.offset,
            ..spot
        }
    }

    /// The characters of the line of `spot`, with the space or the line break that
    /// ends it, and the last place for the caret in it.
    pub(super) fn line_of(&mut self, spot: Spot) -> Option<(Range<usize>, Spot)> {
        let (chapter, at) = self.locate(spot.offset);
        let right = 2.0 * self.typesetter.page().width;
        let pages = self.pages_of(chapter)?;
        let line = pages.line_at(at);
        let line = line - usize::from(spot.upstream && line > 0);
        let (source, end) = (pages.line_source(line), pages.spot_in(line, right));
        let start = self.starts[chapter];
        let source = start + source.start..start + source.end;
        Some((source, self.in_book(chapter, end)))
    }

    /// The place of the caret after `step` from `spot`, as near as possible
    /// to `x`. Over the first line it is the start of the text, and under the last
    /// the end.
    pub(super) fn step(&mut self, spot: Spot, step: LineStep, x: f64) -> Option<Spot> {
        match step {
            LineStep::Lines(count) => self.step_lines(spot, count, x),
            LineStep::Pages(count) => {
                let place = self.place(spot)?;
                let page = i64::try_from(place.page).ok()? + i64::from(count);
                let Ok(mut page) = usize::try_from(page) else {
                    return Some(Spot::default());
                };
                // A page of footnotes has no line of the text: the caret would stay at
                // the end of the one before it, so it goes on to the next page.
                loop {
                    // The chapter that begins there may not have been counted.
                    self.set(self.chapter_of_page(page));
                    if page >= self.page_count() {
                        return Some(self.end());
                    }
                    let found = self.spot_at(page, x, place.y + place.height / 2.0)?;
                    if count < 0 || self.place(found)?.page > place.page {
                        return Some(found);
                    }
                    page += 1;
                }
            }
        }
    }

    fn end(&self) -> Spot {
        Spot {
            offset: self.len(),
            upstream: false,
        }
    }

    fn step_lines(&mut self, spot: Spot, count: i32, x: f64) -> Option<Spot> {
        let (mut chapter, at) = self.locate(spot.offset);
        let pages = self.pages_of(chapter)?;
        let line = pages.line_at(at);
        let line = line - usize::from(spot.upstream && line > 0);
        let mut line = i64::try_from(line).ok()? + i64::from(count);
        // Goes through the chapters until the line is in one of them.
        loop {
            let lines = i64::try_from(self.pages_of(chapter)?.line_count()).ok()?;
            if line >= lines {
                if chapter + 1 == self.slots.len() {
                    return Some(self.end());
                }
                line -= lines;
                chapter += 1;
            } else if line < 0 {
                if chapter == 0 {
                    return Some(Spot::default());
                }
                chapter -= 1;
                line += i64::try_from(self.pages_of(chapter)?.line_count()).ok()?;
            } else {
                break;
            }
        }
        let line = usize::try_from(line).ok()?;
        let spot = self.pages_of(chapter)?.spot_in(line, x);
        Some(self.in_book(chapter, spot))
    }

    /// The parts of paragraphs on `page`, once its chapter is set, with the first
    /// character of the chapter.
    pub(super) fn pieces(&self, page: usize) -> (usize, Vec<Piece<'_>>) {
        let chapter = self.chapter_of_page(page);
        let pages = self.slots.get(chapter).and_then(|slot| slot.pages.as_ref());
        let own = page - self.first_page(chapter);
        (
            self.starts[chapter],
            pages.map(|pages| pages.pieces(own)).unwrap_or_default(),
        )
    }

    /// The placeholder shown at `offset`.
    pub(super) fn chip_at(&mut self, offset: usize) -> Option<Chip> {
        if offset >= self.len() {
            return None;
        }
        let (chapter, at) = self.locate(offset);
        self.pages_of(chapter)?.chip_at(at).cloned()
    }
}

/// Characters of a chapter of `book`, with the line break after it.
fn chapter_len(book: &Manuscript, chapter: Uuid) -> usize {
    // The chapter is one of the book's own.
    book.chapter_len(chapter).unwrap_or(0) + 1
}
