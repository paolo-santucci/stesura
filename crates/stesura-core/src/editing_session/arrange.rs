//! Moving, adding and deleting cards of the outline: several at once, and in and
//! out of the manuscript (OUT-06, OUT-07, OUT-09).
//!
//! A card is a chapter, a section or a loose card. Every edit here computes the
//! whole book it leads to from the book as it is, in memory, and
//! [`EditingSession::rearrange`] then makes that book the one of the session as one
//! step of the history. The sketch and the notes of a card are stored under its
//! identifier, which it keeps outside the manuscript, so they need no move.

use super::darlings::{chapter_darling, holds_text, item_body, passage_darling};
use super::notes::Difference;
use super::outline::{
    is_undivided_blank, require_scene, sketch_to_chapter, sketch_to_section, start_in,
};
use super::passages::identifiers;
use super::structure::joined_notes;
use super::*;
use crate::document::fragment::{collect_identifiers, with_fresh_identifiers};
use crate::document::model::{
    Body, ChapterDocument, DarlingId, LineEnding, NoteId, SectionId, SectionMark,
};
use crate::document::section_blocks::SectionBlocks;
use crate::document::{
    CutDate, Darling, DarlingKind, ItemLists, LooseCard, LooseKind, Note, NoteRole, NoteTarget,
    SectionNote,
};
use crate::manuscript::SectionPlace;
use crate::markdown::demote::InTextId;
use crate::markdown::{parse_body, parse_item_body};
use crate::page_kind::ChapterKind;
use crate::pasted_outline::OutlineEntry;
use crate::storage::ChapterReplacement;

/// A card of the outline, by where it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Card {
    Chapter(Uuid),
    Section(SectionPlace),
    Loose(Uuid),
}

/// A place for cards, counted in the book as it is, moved cards included: they go
/// before what is there now, or at the end one past the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardPlace {
    /// Among the chapters, where a section becomes a chapter of its own.
    Chapter(usize),
    /// Among the sections of a chapter, where a chapter becomes sections.
    Section(SectionPlace),
    /// Among the loose cards, outside the manuscript.
    Loose(usize),
}

/// What an edit of cards did.
#[derive(Debug, PartialEq, Eq)]
pub struct Arranged {
    pub step: HistoryStep,
    /// The first card that was moved or added, where it is now.
    pub first: Option<Card>,
}

/// A book after an edit of cards, and the first card of it that is new there.
struct Rearranged {
    book: Manuscript,
    first: Option<Card>,
}

/// A card out of its place.
enum Taken {
    Chapter(Arc<ChapterDocument>),
    Section(SectionBlocks),
    Loose(LooseCard),
}

impl EditingSession {
    /// Moves `cards` to `to`, together and in the order they have in the book, as
    /// one history entry. A section whose chapter moves too goes with it.
    ///
    /// Between chapters a section becomes an untitled chapter; among sections a
    /// chapter becomes sections, its title and sketch the sketch of the first. A
    /// card that leaves the manuscript takes its words, title and notes along and
    /// comes back with them. When no chapter would be left, a blank one is made.
    ///
    /// Returns `None` when the cards are there already.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] for an unknown
    /// card or place and [`Error::InvalidStructuralEdit`] where a card cannot go: a
    /// loose chapter anywhere but between chapters, a chapter into itself, a page
    /// that does not tell the story out of the book or among sections, and a second
    /// Contents. [`SessionError::Storage`] when a write fails. Nothing changed then.
    pub fn move_cards(
        &mut self,
        cards: &[Card],
        to: CardPlace,
    ) -> std::result::Result<Option<Arranged>, SessionError> {
        self.rearrange(cards.first().copied(), |live| {
            let to = place_without(live, cards, to);
            let (taken, left) = take(live, cards)?;
            put(live, left, taken, to)
        })
    }

    /// Deletes `cards` as one history entry. Their words go to the Darlings, dated
    /// `cut`, and so does a sketch whose card had no words to come back with. When
    /// no chapter would be left, a blank one is made.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] for an unknown
    /// card and [`Error::ProtectedContent`] for a section with content this build
    /// does not edit. [`SessionError::Storage`] when a write fails. Nothing changed
    /// then.
    pub fn delete_cards(
        &mut self,
        cards: &[Card],
        cut: Option<CutDate>,
    ) -> std::result::Result<Option<Arranged>, SessionError> {
        self.rearrange(cards.first().copied(), |live| {
            let passages = section_darlings(live, cards, cut)?;
            let (taken, mut left) = take(live, cards)?;
            let mut items = left.items().clone();
            let mut darlings = items.darlings().to_vec();
            darlings.extend(passages);
            for card in &taken {
                let kept = kept_of(card, &mut items, cut)?;
                darlings.extend(kept);
            }
            // Numbered at the end, so that they are listed as the cards were.
            let known = items.darlings().len();
            let first = items.next_darling_order();
            for (order, darling) in (first..).zip(&mut darlings[known..]) {
                darling.order = order;
            }
            left.set_items(items.with_darlings(darlings)?);
            let book = with_a_chapter(left);
            Ok(Rearranged { book, first: None })
        })
    }

    /// Adds an empty loose card at `index` among the others, to note an idea on.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] for an index past
    /// the end.
    pub fn add_loose_card(
        &mut self,
        index: usize,
    ) -> std::result::Result<Option<Arranged>, SessionError> {
        self.rearrange(None, |live| {
            let blank = SectionBlocks::blank(SectionMark::Unmarked)?;
            let to = CardPlace::Loose(index);
            put(live, live.clone(), vec![Taken::Section(blank)], to)
        })
    }

    /// Adds a card for each of `entries`, whose text is its sketch, at `to`, as one
    /// history entry. Between chapters the entries of depth 0 are chapters and the
    /// deeper ones sections of them; elsewhere each is a card of the place.
    ///
    /// `on` is the card the author pasted on: when it has nothing in it yet, the new
    /// cards take its place.
    ///
    /// # Errors
    /// As [`EditingSession::move_cards`], and [`SessionError::Rejected`] with
    /// [`Error::UnsupportedText`] for a text a sketch cannot hold.
    pub fn insert_outline(
        &mut self,
        entries: &[OutlineEntry],
        to: CardPlace,
        on: Option<Card>,
    ) -> std::result::Result<Option<Arranged>, SessionError> {
        if entries.is_empty() {
            return Ok(None);
        }
        self.rearrange(on, |live| {
            let on = on.filter(|&card| is_empty_card(live, card));
            let on = on.as_slice();
            let to = place_without(live, on, to);
            let (replaced, mut left) = take(live, on)?;
            let mut taken: Vec<Taken> = Vec::new();
            let mut records = left.items().sections().to_vec();
            // The card that goes had at most a blank record.
            for card in replaced {
                let id = match card {
                    Taken::Section(section) => section.mark,
                    Taken::Loose(card) => SectionMark::Marked(SectionId::from_uuid(card.id)),
                    Taken::Chapter(_) => continue,
                };
                records.retain(|record| SectionMark::Marked(record.id) != id);
            }
            let mut notes = left.items().notes().to_vec();
            let mut order = left.items().next_note_order();
            for entry in entries {
                let sketch = sketch_of(&entry.text)?;
                let id = SectionId::new();
                let section = SectionBlocks::blank(SectionMark::Marked(id))?;
                let record = SectionNote {
                    id,
                    card: sketch.clone(),
                    dismissed: false,
                };
                if !matches!(to, CardPlace::Chapter(_)) {
                    records.push(record);
                    taken.push(Taken::Section(section));
                    continue;
                }
                match taken.last_mut() {
                    Some(Taken::Chapter(chapter)) if entry.depth > 0 => {
                        let mut sections = chapter.section_blocks();
                        // The first section is where its blank chapter starts.
                        sections.retain(|own| own.mark != SectionMark::Unmarked);
                        sections.push(section);
                        *chapter = Arc::new(chapter.with_section_blocks(sections)?);
                        records.push(record);
                    }
                    _ => {
                        let chapter = blank_chapter();
                        notes.push(Note {
                            id: NoteId::new(),
                            target: NoteTarget::Chapter(chapter.id()),
                            role: NoteRole::Outline,
                            order,
                            body: sketch,
                        });
                        order += 1;
                        taken.push(Taken::Chapter(chapter));
                    }
                }
            }
            let items = left.items().with_sections(records)?.with_notes(notes)?;
            left.set_items(items);
            put(live, left, taken, to)
        })
    }

    /// Adds a copy of `pages`, which come from a manuscript written elsewhere, before
    /// the chapter `index` or at the end, as one history entry. Their words count as
    /// carried over and not as written today.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with [`Error::InvalidLocation`] for an index past the
    /// end and [`Error::InvalidStructuralEdit`] for a second Contents.
    /// [`SessionError::Storage`] when a write fails. Nothing changed then.
    pub fn insert_pages(
        &mut self,
        pages: &Manuscript,
        index: usize,
    ) -> std::result::Result<Option<Arranged>, SessionError> {
        self.rearrange(None, |live| {
            let mut identifiers = identifiers(live);
            let mut taken = Vec::with_capacity(pages.chapters().len());
            for page in pages.chapters() {
                let body = with_fresh_identifiers(page.body(), &identifiers)?;
                collect_identifiers(&body, &mut identifiers);
                let title = page.title().map(str::to_owned);
                let copy = ChapterDocument::new(Uuid::new_v4(), title, body);
                taken.push(Taken::Chapter(Arc::new(copy.of_kind(page.kind()))));
            }
            put(live, live.clone(), taken, CardPlace::Chapter(index))
        })
    }

    /// Makes the book that `change` gives for the live one that of the session, as
    /// one history entry; `None` when they are the same. `from` is the card the edit
    /// starts at, for the caret.
    ///
    /// A change of texts and items alone stays in memory. One of the list of
    /// chapters is written: first every record of both books, then the chapters,
    /// so that an interruption can leave a text twice but never lose it. `change`
    /// is then asked again, for the text the save before left.
    ///
    /// # Errors
    /// [`SessionError::Rejected`] with the errors of `change`, and
    /// [`SessionError::Storage`] when a write fails. Nothing changed then.
    fn rearrange(
        &mut self,
        from: Option<Card>,
        change: impl Fn(&Manuscript) -> Result<Rearranged>,
    ) -> std::result::Result<Option<Arranged>, SessionError> {
        let mut after = change(&self.live).map_err(SessionError::Rejected)?;
        if after.book == self.live {
            return Ok(None);
        }
        if same_chapters(&self.live, &after.book) {
            let caret_before = caret_at(&self.live, from);
            let caret = caret_after(&after, caret_before);
            let changes = whole_changes(&self.live, &after.book);
            let outcome = self.record_carried_edit(after.book, caret_before, caret, changes);
            let EditOutcome::Applied { caret, report } = outcome else {
                return Ok(None);
            };
            let step = step_of(caret, report.place(), report);
            return Ok(Some(Arranged {
                step,
                first: after.first,
            }));
        }
        self.close_group();
        self.barrier()?;
        after = change(&self.live).map_err(SessionError::Rejected)?;
        let caret_before = caret_at(&self.live, from);
        let caret = caret_after(&after, caret_before);
        let BookSlot::Home(book) = &self.book else {
            return Err(SessionError::Rejected(Error::ReopenRequired));
        };
        let items = after.book.items().clone();
        let steps = items.joined_with(self.live.items()).and_then(|both| {
            let chapters = after.book.chapters();
            let replacement = ChapterReplacement::rearranged(&self.library, book, chapters)?;
            Ok([
                CompositeStep::Items(both),
                CompositeStep::Chapters(Box::new(replacement)),
                CompositeStep::Items(items),
            ])
        });
        let steps = steps.map_err(SessionError::Rejected)?;
        let step = self.run_steps(&steps, |_| (caret_before, caret))?;
        Ok(step.map(|step| Arranged {
            step,
            first: after.first,
        }))
    }
}

/// Whether two books list the same chapters: only their texts may differ.
fn same_chapters(before: &Manuscript, after: &Manuscript) -> bool {
    let (before, after) = (before.chapters(), after.chapters());
    let same = |(a, b): (&Arc<ChapterDocument>, &Arc<ChapterDocument>)| {
        a.id() == b.id() && a.title() == b.title() && a.kind() == b.kind()
    };
    before.len() == after.len() && before.iter().zip(after).all(same)
}

/// The chapters with another text, each as replaced whole: a moved section leaves no
/// smaller range that holds the change.
fn whole_changes(before: &Manuscript, after: &Manuscript) -> Vec<ChapterChange> {
    let pairs = before.chapters().iter().zip(after.chapters());
    pairs
        .filter(|(old, new)| old.body() != new.body())
        .map(|(old, new)| ChapterChange {
            chapter: new.id(),
            old: 0..old.body().offsets().len(),
            new_len: new.body().offsets().len(),
        })
        .collect()
}

/// Where the text of `card` starts; the start of the book for a loose card.
fn caret_at(live: &Manuscript, card: Option<Card>) -> Position {
    let start = Position {
        chapter: live.chapters()[0].id(),
        offset: 0,
    };
    match card {
        Some(Card::Chapter(chapter)) => Position { chapter, offset: 0 },
        Some(Card::Section(place)) => start_in(live, place).unwrap_or(start),
        Some(Card::Loose(_)) | None => start,
    }
}

/// The caret an edit leaves: at the first card it put in the text, else where it was
/// as far as that place is still there.
fn caret_after(after: &Rearranged, before: Position) -> Position {
    let placed = |card: &Card| !matches!(card, Card::Loose(_));
    if let Some(card) = after.first.filter(placed) {
        return caret_at(&after.book, Some(card));
    }
    let mut chapters = after.book.chapters().iter();
    match chapters.find(|chapter| chapter.id() == before.chapter) {
        Some(chapter) => Position {
            offset: before.offset.min(chapter.body().offsets().len()),
            ..before
        },
        None => caret_at(&after.book, None),
    }
}

/// `to` counted without `cards`.
fn place_without(live: &Manuscript, cards: &[Card], to: CardPlace) -> CardPlace {
    match to {
        CardPlace::Chapter(index) => {
            let before = live.chapters().iter().take(index);
            let gone = before.filter(|chapter| cards.contains(&Card::Chapter(chapter.id())));
            CardPlace::Chapter(index - gone.count())
        }
        CardPlace::Section(place) => {
            let at = |index| Card::Section(SectionPlace { index, ..place });
            let gone = (0..place.index).filter(|&index| cards.contains(&at(index)));
            let index = place.index - gone.count();
            CardPlace::Section(SectionPlace { index, ..place })
        }
        CardPlace::Loose(index) => {
            let before = live.items().loose().iter().take(index);
            let gone = before.filter(|card| cards.contains(&Card::Loose(card.id)));
            CardPlace::Loose(index - gone.count())
        }
    }
}

/// `cards` out of the book, in its order, and the book without them, which can be
/// without a chapter. A chapter that loses all its sections stays, blank.
///
/// # Errors
/// [`Error::InvalidLocation`] for a card the book does not hold.
fn take(live: &Manuscript, cards: &[Card]) -> Result<(Vec<Taken>, Manuscript)> {
    let is_there = |card: &Card| match *card {
        Card::Chapter(id) => live.chapters().iter().any(|chapter| chapter.id() == id),
        Card::Section(place) => live.section_extent(place).is_some(),
        Card::Loose(id) => live.items().loose().iter().any(|card| card.id == id),
    };
    if !cards.iter().all(is_there) {
        return Err(Error::InvalidLocation);
    }
    let mut taken = Vec::new();
    let mut chapters = Vec::new();
    for chapter in live.chapters() {
        if cards.contains(&Card::Chapter(chapter.id())) {
            taken.push(Taken::Chapter(Arc::clone(chapter)));
            continue;
        }
        let known = taken.len();
        let mut kept = Vec::new();
        for (index, section) in chapter.section_blocks().into_iter().enumerate() {
            let place = SectionPlace {
                chapter: chapter.id(),
                index,
            };
            if cards.contains(&Card::Section(place)) {
                require_scene(chapter, index)?;
                taken.push(Taken::Section(section));
            } else {
                kept.push(section);
            }
        }
        chapters.push(if taken.len() == known {
            Arc::clone(chapter)
        } else {
            Arc::new(chapter.with_section_blocks(kept)?)
        });
    }
    let loose = live.items().loose().iter().cloned();
    let (out, kept): (Vec<_>, Vec<_>) =
        loose.partition(|card| cards.contains(&Card::Loose(card.id)));
    taken.extend(out.into_iter().map(Taken::Loose));
    let mut left = live.with_chapters(chapters);
    left.set_items(live.items().with_loose(kept)?);
    Ok((taken, left))
}

/// `left` with `taken` at `to`. `live` is the book they were taken from.
///
/// # Errors
/// Those of [`EditingSession::move_cards`].
fn put(
    live: &Manuscript,
    left: Manuscript,
    taken: Vec<Taken>,
    to: CardPlace,
) -> Result<Rearranged> {
    match to {
        CardPlace::Chapter(_) if live.is_screenplay() => Err(Error::InvalidStructuralEdit),
        CardPlace::Chapter(index) => put_chapters(live, left, taken, index),
        CardPlace::Section(place) => put_sections(live, left, taken, place),
        CardPlace::Loose(index) => put_loose(left, taken, index),
    }
}

fn put_chapters(
    live: &Manuscript,
    left: Manuscript,
    taken: Vec<Taken>,
    index: usize,
) -> Result<Rearranged> {
    let mut identifiers = identifiers(live);
    let mut items = left.items().clone();
    let mut chapters = left.chapters().to_vec();
    if index > chapters.len() {
        return Err(Error::InvalidLocation);
    }
    let mut placed = Vec::with_capacity(taken.len());
    // The sections that open a chapter now: it takes over their sketch below.
    let mut opened = Vec::new();
    for card in taken {
        let section = match card {
            Taken::Chapter(chapter) => {
                placed.push(chapter);
                continue;
            }
            Taken::Section(section) => section,
            Taken::Loose(card) => match &card.kind {
                LooseKind::Section => section_of(&card, &mut identifiers, &mut items)?,
                LooseKind::Chapter { title, page } => {
                    let is_there = live.chapters().iter().any(|own| own.id() == card.id);
                    let id = if is_there { Uuid::new_v4() } else { card.id };
                    let body = text_of(&card, &mut identifiers)?;
                    let chapter = ChapterDocument::new(id, title.clone(), body).of_kind(*page);
                    placed.push(Arc::new(chapter));
                    continue;
                }
            },
        };
        let (id, section) = identified(section);
        opened.push(id);
        let chapter = blank_chapter().with_section_blocks(vec![section])?;
        placed.push(Arc::new(chapter));
    }
    let first = placed.first().map(|chapter| Card::Chapter(chapter.id()));
    chapters.splice(index..index, placed);
    let is_contents = |chapter: &&Arc<ChapterDocument>| chapter.kind() == ChapterKind::Contents;
    if chapters.iter().filter(is_contents).count() > 1 {
        return Err(Error::InvalidStructuralEdit);
    }
    let mut book = left.with_chapters(chapters);
    book.set_items(items);
    for section in opened {
        let items = sketch_to_chapter(&book, section)?;
        book.set_items(items);
    }
    Ok(Rearranged { book, first })
}

fn put_sections(
    live: &Manuscript,
    mut left: Manuscript,
    taken: Vec<Taken>,
    place: SectionPlace,
) -> Result<Rearranged> {
    let mut chapters = left.chapters().to_vec();
    let own = chapters
        .iter()
        .position(|chapter| chapter.id() == place.chapter);
    let Some(own) = own else {
        let is_moved = live.chapters().iter().any(|c| c.id() == place.chapter);
        return Err(if is_moved {
            Error::InvalidStructuralEdit
        } else {
            Error::InvalidLocation
        });
    };
    let mut sections = chapters[own].section_blocks();
    if !chapters[own].kind().tells_story() {
        return Err(Error::InvalidStructuralEdit);
    }
    if place.index > sections.len() {
        return Err(Error::InvalidLocation);
    }
    let mut identifiers = identifiers(live);
    let mut placed = Vec::new();
    for card in taken {
        match card {
            Taken::Section(section) => placed.push(section),
            Taken::Loose(card) if card.kind == LooseKind::Section => {
                let mut items = left.items().clone();
                placed.push(section_of(&card, &mut identifiers, &mut items)?);
                left.set_items(items);
            }
            Taken::Loose(_) => return Err(Error::InvalidStructuralEdit),
            Taken::Chapter(chapter) => {
                if !chapter.kind().tells_story() {
                    return Err(Error::InvalidStructuralEdit);
                }
                let mut own = chapter.section_blocks();
                let (first, opening) = identified(own.remove(0));
                own.insert(0, opening);
                let marked = chapter.with_section_blocks(own.clone())?;
                let items = sketch_to_section(&left, &marked, first)?;
                let joined = joined_notes(&items, place.chapter, chapter.id())?;
                left.set_items(joined.unwrap_or(items));
                placed.extend(own);
            }
        }
    }
    require_scene(&chapters[own], place.index)?;
    let index = if is_undivided_blank(&left, chapters[own].kind(), &sections) {
        sections.clear();
        0
    } else {
        place.index
    };
    sections.splice(index..index, placed);
    // One blank section alone is an undivided chapter unless it has a record.
    let mut items = left.items().clone();
    if let [only] = sections.as_mut_slice() {
        if only.is_blank() {
            let (id, marked) = identified(only.clone());
            *only = marked;
            items = with_record(&items, id)?;
        }
    }
    chapters[own] = Arc::new(chapters[own].with_section_blocks(sections)?);
    let mut book = left.with_chapters(chapters);
    book.set_items(items);
    let first = Card::Section(SectionPlace { index, ..place });
    Ok(Rearranged {
        book,
        first: Some(first),
    })
}

fn put_loose(left: Manuscript, taken: Vec<Taken>, index: usize) -> Result<Rearranged> {
    let mut loose = left.items().loose().to_vec();
    if index > loose.len() {
        return Err(Error::InvalidLocation);
    }
    let first = left.items().next_loose_order();
    let mut placed = Vec::with_capacity(taken.len());
    for (order, card) in (first..).zip(taken) {
        placed.push(match card {
            Taken::Loose(card) => card,
            Taken::Section(section) => {
                let (id, section) = identified(section);
                let blank = section.is_blank();
                let body = Body::new(SectionMark::Unmarked, section.blocks, LineEnding::None)?;
                LooseCard {
                    id: id.uuid(),
                    kind: LooseKind::Section,
                    order,
                    body: if blank {
                        parse_item_body("")
                    } else {
                        item_body(&body)
                    },
                }
            }
            Taken::Chapter(chapter) if chapter.kind().tells_story() => LooseCard {
                id: chapter.id(),
                kind: LooseKind::Chapter {
                    title: chapter.title().map(str::to_owned),
                    page: chapter.kind(),
                },
                order,
                body: item_body(chapter.body()),
            },
            Taken::Chapter(_) => return Err(Error::InvalidStructuralEdit),
        });
    }
    let first = placed.first().map(|card| Card::Loose(card.id));
    loose.splice(index..index, placed);
    // Cards added at the end leave the files of the others as they are.
    let listed = |pair: &[LooseCard]| (pair[0].order, pair[0].id) < (pair[1].order, pair[1].id);
    if !loose.windows(2).all(listed) {
        for (order, card) in (0..).zip(&mut loose) {
            card.order = order;
        }
    }
    let mut book = with_a_chapter(left);
    book.set_items(book.items().with_loose(loose)?);
    Ok(Rearranged { book, first })
}

/// `book` with a blank chapter when it has none left.
fn with_a_chapter(book: Manuscript) -> Manuscript {
    if book.chapters().is_empty() {
        return book.with_chapters(vec![blank_chapter()]);
    }
    book
}

fn blank_chapter() -> Arc<ChapterDocument> {
    Arc::new(ChapterDocument::new(Uuid::new_v4(), None, parse_body("")))
}

/// `section` with an identity, the one it has or a new one.
fn identified(mut section: SectionBlocks) -> (SectionId, SectionBlocks) {
    let id = match section.mark {
        SectionMark::Marked(id) => id,
        SectionMark::Unmarked => SectionId::new(),
    };
    section.mark = SectionMark::Marked(id);
    (id, section)
}

/// The prose of `card` for the text of a book that holds the identifiers `taken`:
/// one that is there again, after an Undo in another place, gets a new name.
fn text_of(card: &LooseCard, taken: &mut HashSet<InTextId>) -> Result<Body> {
    let body = with_fresh_identifiers(&card.text_body(), taken)?;
    collect_identifiers(&body, taken);
    Ok(body)
}

/// The loose section `card` as a section of the text; see [`text_of`]. When the book
/// holds the section too, this one gets a copy of the sketch.
fn section_of(
    card: &LooseCard,
    taken: &mut HashSet<InTextId>,
    items: &mut ItemLists,
) -> Result<SectionBlocks> {
    let body = text_of(card, taken)?;
    let mut id = SectionId::from_uuid(card.id);
    if !taken.insert(InTextId::Section(id)) {
        let record = items.section(id).cloned();
        id = SectionId::new();
        let mut records = items.sections().to_vec();
        records.extend(record.map(|record| SectionNote { id, ..record }));
        *items = items.with_sections(records)?;
    }
    let mark = SectionMark::Marked(id);
    if body.blocks().is_empty() {
        return SectionBlocks::blank(mark);
    }
    Ok(SectionBlocks {
        mark,
        blocks: body.blocks().to_vec(),
    })
}

/// `items` with a record for section `id`, blank when it had none.
fn with_record(items: &ItemLists, id: SectionId) -> Result<ItemLists> {
    if items.section(id).is_some() {
        return Ok(items.clone());
    }
    let mut records = items.sections().to_vec();
    records.push(SectionNote {
        id,
        card: parse_item_body(""),
        dismissed: false,
    });
    items.with_sections(records)
}

/// The words of the sections among `cards` as Darlings that know where they were.
fn section_darlings(
    live: &Manuscript,
    cards: &[Card],
    cut: Option<CutDate>,
) -> Result<Vec<Darling>> {
    let mut darlings = Vec::new();
    for chapter in live.chapters() {
        if cards.contains(&Card::Chapter(chapter.id())) {
            continue;
        }
        for index in 0..chapter.section_starts().len() {
            let place = SectionPlace {
                chapter: chapter.id(),
                index,
            };
            let picked = cards.contains(&Card::Section(place));
            if let Some(extent) = live.section_extent(place).filter(|_| picked) {
                darlings.extend(passage_darling(chapter, extent, 0, cut)?);
            }
        }
    }
    Ok(darlings)
}

/// What the Darlings keep of a deleted card beside the words of
/// [`section_darlings`]. The records they keep instead leave `items`. A chapter with
/// words keeps its notes and sketches in the book: they come back with it.
fn kept_of(card: &Taken, items: &mut ItemLists, cut: Option<CutDate>) -> Result<Vec<Darling>> {
    let mut kept = Vec::new();
    let loose = match card {
        Taken::Loose(card) => Some(card),
        Taken::Chapter(_) | Taken::Section(_) => None,
    };
    let chapter = match (card, loose.map(|card| &card.kind)) {
        (Taken::Chapter(chapter), _) => Some(Arc::clone(chapter)),
        (Taken::Loose(card), Some(LooseKind::Chapter { title, .. })) => {
            let chapter = ChapterDocument::new(card.id, title.clone(), card.text_body());
            Some(Arc::new(chapter))
        }
        _ => None,
    };
    let mut sections = Vec::new();
    if let Some(chapter) = &chapter {
        if let Some(darling) = chapter_darling(chapter, 0, cut) {
            return Ok(vec![darling]);
        }
        sections.extend(chapter.section_starts().into_iter().map(|start| start.mark));
    }
    match (card, loose) {
        (Taken::Section(section), _) => sections.push(section.mark),
        (_, Some(card)) if card.kind == LooseKind::Section => {
            let id = SectionId::from_uuid(card.id);
            sections.push(SectionMark::Marked(id));
            if holds_text(&card.text_body()) {
                kept.push(loose_darling(card.body.clone(), cut));
            }
        }
        _ => {}
    }
    // The sketches: the one of the chapter, then those of its sections.
    let mut sketches = Vec::new();
    let mut notes = items.notes().to_vec();
    if let Some(chapter) = &chapter {
        let target = NoteTarget::Chapter(chapter.id());
        notes.retain(|note| {
            let is_sketch = note.target == target && note.role == NoteRole::Outline;
            if is_sketch {
                sketches.push(note.body.clone());
            }
            !is_sketch
        });
    }
    let mut records = items.sections().to_vec();
    records.retain(|record| {
        let is_gone = sections.contains(&SectionMark::Marked(record.id));
        if is_gone {
            sketches.push(record.card.clone());
        }
        !is_gone
    });
    *items = items.with_notes(notes)?.with_sections(records)?;
    let mut written = sketches.into_iter().filter(holds_text);
    if let Some(mut sketch) = written.next() {
        for next in written {
            sketch = Body::merged(&sketch, &next)?;
        }
        kept.push(loose_darling(sketch, cut));
    }
    Ok(kept)
}

/// A Darling that was in no place of the text. The caller numbers it.
fn loose_darling(body: Body, cut: Option<CutDate>) -> Darling {
    Darling {
        id: DarlingId::new(),
        kind: DarlingKind::Passage,
        cut,
        origin: None,
        order: 0,
        body,
    }
}

/// `text` as the body of a sketch: what the author reads, not Markdown.
fn sketch_of(text: &str) -> Result<Body> {
    let blank = parse_item_body("");
    Difference::between("", text).map_or(Ok(blank.clone()), |written| written.applied(&blank))
}

/// Whether the author has put nothing in `card` yet.
fn is_empty_card(live: &Manuscript, card: Card) -> bool {
    match card {
        Card::Chapter(id) => live.outline_of(id).is_some_and(|chapter| {
            let is_blank = chapter.title.is_none() && chapter.sketch.is_empty();
            is_blank && chapter.words == 0 && chapter.parts == 1 && chapter.sections.is_empty()
        }),
        Card::Section(place) => live
            .outline_of(place.chapter)
            .and_then(|chapter| chapter.section(place).cloned())
            .is_some_and(|section| section.words == 0 && section.sketch.is_empty()),
        Card::Loose(id) => {
            let loose = live.loose_outline();
            let card = loose.iter().find(|card| card.id == id);
            card.is_some_and(|card| card.words == 0 && card.sketch.is_empty())
        }
    }
}

#[cfg(test)]
mod tests;
