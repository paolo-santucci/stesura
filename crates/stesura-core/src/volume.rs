//! A shelf bound into one book: which pages it has, how they are numbered and the one
//! text they make (BND-02, BND-03).
//!
//! The books are never changed. A volume has pages of its own, such as its copyright and
//! its dedication, which stand before and after the books; [`outline`] says in what order,
//! and [`bind`] makes from both the manuscript that an export publishes. Nothing here
//! reads a disk or translates a word: the caller names the pages from the [`PageRole`] of
//! each.

mod order;
mod pages;

pub use order::Arrangement;
pub use pages::{add_page, move_page};

use crate::document::model::{Alignment, Block, Body, ChapterDocument, ParagraphStyle};
use crate::manuscript::Manuscript;
use crate::markdown::parse_chapter;
use crate::page_kind::{place_for, ChapterKind, PageGroup, PageRole};
use crate::{Error, Result};
use uuid::Uuid;

/// Where the books stand among the pages of the volume.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BooksPlace {
    /// Where a publisher puts them: after the pages at the front and before an epilogue
    /// and the pages at the back.
    #[default]
    Usual,
    /// In front of this page. When the page is gone, as [`BooksPlace::Usual`].
    Before(Uuid),
    /// After every page.
    Last,
}

impl BooksPlace {
    /// How many of `pages` stand before the books.
    #[must_use]
    pub fn index(self, pages: &[(Uuid, ChapterKind)]) -> usize {
        let named = match self {
            Self::Usual => None,
            Self::Before(page) => pages.iter().position(|(id, _)| *id == page),
            Self::Last => Some(pages.len()),
        };
        let is_after =
            |kind: ChapterKind| kind == ChapterKind::Epilogue || kind.group() == PageGroup::Back;
        let usual = pages.iter().position(|(_, kind)| is_after(*kind));
        named.or(usual).unwrap_or(pages.len())
    }

    /// The place with `index` of `pages` before the books. Where they would usually be it
    /// is [`BooksPlace::Usual`], so that a page added later finds its side of them.
    #[must_use]
    pub fn at(index: usize, pages: &[(Uuid, ChapterKind)]) -> Self {
        if index == Self::Usual.index(pages) {
            return Self::Usual;
        }
        pages
            .get(index)
            .map_or(Self::Last, |(id, _)| Self::Before(*id))
    }
}

/// One line of the volume, in reading order: a page of its own or a whole book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// Page number `.0` of the volume.
    Page(usize),
    /// Book number `.0` of the shelf.
    Book(usize),
}

/// The volume with `books` books after the first `before` of its `pages` pages.
#[must_use]
pub fn outline(pages: usize, before: usize, books: usize) -> Vec<Entry> {
    let (front, back) = (0..before.min(pages), before.min(pages)..pages);
    front
        .map(Entry::Page)
        .chain((0..books).map(Entry::Book))
        .chain(back.map(Entry::Page))
        .collect()
}

/// Where a new page of `kind` goes in a volume whose books stand after the first
/// `before` of `pages`: its index among the pages, and how many stand before the books
/// once it is there.
#[must_use]
pub fn place_of_new(kind: ChapterKind, pages: &[ChapterKind], before: usize) -> (usize, usize) {
    let before = before.min(pages.len());
    let mut all = pages.to_vec();
    // The books are the story: one chapter stands for them.
    all.insert(before, ChapterKind::Chapter);
    match place_for(kind, &all, before) {
        index if index <= before && kind != ChapterKind::Chapter => (index, before + 1),
        index => (index - 1, before),
    }
}

/// How the books of a volume are announced and numbered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Numbering {
    /// Each book is a Part: a page with its title opens it.
    pub parts: bool,
    /// The chapters are counted through the whole volume, and not again in each book.
    pub continuous: bool,
}

/// A book of the volume.
#[derive(Clone, Debug)]
pub struct BoundBook {
    pub title: String,
    pub manuscript: Manuscript,
}

/// A volume as one text.
#[derive(Clone, Debug)]
pub struct BoundText {
    /// Its pages, each with an identifier of its own: the same page can be in two books.
    pub manuscript: Manuscript,
    /// What each page is called and numbered, in the same order. It can differ from what
    /// [`Manuscript::page_roles`] says, which knows nothing of the books.
    pub names: Vec<(PageRole, Option<String>)>,
}

/// Makes one text of the `pages` of a volume and its `books`, which stand after the
/// first `before` of them. Every book is there once and whole, but for its Contents: the
/// volume has one of its own, which is added after the pages at the front when the author
/// put none. A page of the volume that is still empty is left out.
///
/// # Errors
/// [`Error::InvalidBook`] without a book.
pub fn bind(
    pages: &Manuscript,
    before: usize,
    books: &[BoundBook],
    numbering: Numbering,
) -> Result<BoundText> {
    if books.is_empty() {
        return Err(Error::InvalidBook);
    }
    let own = pages.chapters();
    let mut text = Binder {
        numbering,
        pages: Vec::new(),
        names: Vec::new(),
        chapters: 0,
        parts: 0,
    };
    let has_contents = own.iter().any(|page| page.kind() == ChapterKind::Contents);
    let in_front =
        |page: &&std::sync::Arc<ChapterDocument>| page.kind().group() == PageGroup::Front;
    let contents_at = own.iter().take(before).take_while(in_front).count();
    for (index, entry) in outline(own.len(), before, books.len())
        .into_iter()
        .enumerate()
    {
        if index == contents_at && !has_contents {
            text.add_contents();
        }
        match entry {
            Entry::Page(page) => text.add_own(&own[page]),
            Entry::Book(book) => text.add_book(&books[book])?,
        }
    }
    Ok(BoundText {
        manuscript: Manuscript::new(text.pages)?,
        names: text.names,
    })
}

/// The text of a page that has only a heading.
fn empty() -> Body {
    parse_chapter(Uuid::nil(), None, "").body().clone()
}

/// The text of `page`, from a book whose prose stands as `book`. The volume has no
/// alignment of its own, so each paragraph that followed its book says it (EDT-05).
fn settled(page: &ChapterDocument, book: Alignment) -> Result<Body> {
    let body = page.body();
    let body_prose = ParagraphStyle::Body;
    let own = body_prose.alignment_on(page.kind(), book);
    if own == body_prose.alignment_on(page.kind(), Alignment::default()) {
        return Ok(body.clone());
    }
    let blocks = body.blocks().iter().map(|block| match block {
        Block::Paragraph(paragraph) if paragraph.style() == body_prose => {
            Block::Paragraph(paragraph.restyled(ParagraphStyle::Aligned(own)))
        }
        block => block.clone(),
    });
    Body::new(body.first_section(), blocks.collect(), body.ending())
}

/// The text of a volume while it grows.
struct Binder {
    numbering: Numbering,
    pages: Vec<ChapterDocument>,
    names: Vec<(PageRole, Option<String>)>,
    /// The chapters and the Parts of the volume so far.
    chapters: usize,
    parts: usize,
}

impl Binder {
    /// Adds a page called `role` and `title`, which the export treats as one of `kind`.
    fn add(&mut self, body: Body, role: PageRole, title: Option<String>, kind: ChapterKind) {
        let page = ChapterDocument::new(Uuid::new_v4(), title.clone(), body);
        self.pages.push(page.of_kind(kind));
        self.names.push((role, title));
    }

    fn add_contents(&mut self) {
        let kind = ChapterKind::Contents;
        let role = PageRole {
            kind,
            ..PageRole::default()
        };
        self.add(empty(), role, None, kind);
    }

    /// Adds a page of the volume, unless the author has not written it yet.
    fn add_own(&mut self, page: &ChapterDocument) {
        let kind = page.kind();
        let is_blank = page.body().offsets().len() == 0 && page.title().is_none();
        if is_blank && !matches!(kind, ChapterKind::Contents | ChapterKind::Part) {
            return;
        }
        let number = match kind {
            ChapterKind::Chapter => Some(self.next_chapter()),
            ChapterKind::Part => Some(self.next_part()),
            _ => None,
        };
        let role = PageRole {
            kind,
            number,
            is_alone: false,
        };
        let title = page.title().map(str::to_owned);
        self.add(page.body().clone(), role, title, kind);
    }

    fn add_book(&mut self, book: &BoundBook) -> Result<()> {
        if self.numbering.parts {
            let role = PageRole {
                kind: ChapterKind::Part,
                number: Some(self.next_part()),
                is_alone: false,
            };
            let title = Some(book.title.clone());
            self.add(empty(), role, title, ChapterKind::Part);
        }
        let roles = book.manuscript.page_roles();
        for (page, mut role) in book.manuscript.chapters().iter().zip(roles) {
            let mut title = page.title().map(str::to_owned);
            if self.numbering.continuous && role.kind == ChapterKind::Chapter {
                role.number = Some(self.next_chapter());
                role.is_alone = false;
            }
            // Nothing else would say where a story of one chapter begins.
            if role.is_alone && title.is_none() && !self.numbering.parts {
                title = Some(book.title.clone());
            }
            let kind = match role.kind {
                ChapterKind::Contents => continue,
                // In the Contents they stand under the Part of their book.
                ChapterKind::Prologue | ChapterKind::Epilogue if self.numbering.parts => {
                    ChapterKind::UnnumberedChapter
                }
                kind => kind,
            };
            let body = settled(page, book.manuscript.alignment())?;
            self.add(body, role, title, kind);
        }
        Ok(())
    }

    fn next_chapter(&mut self) -> usize {
        self.chapters += 1;
        self.chapters
    }

    fn next_part(&mut self) -> usize {
        self.parts += 1;
        self.parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ChapterKind::*;

    fn pages(kinds: &[(ChapterKind, &str)]) -> Manuscript {
        let page = |(kind, text): &(ChapterKind, &str)| {
            parse_chapter(Uuid::new_v4(), None, text).of_kind(*kind)
        };
        Manuscript::new(kinds.iter().map(page).collect()).unwrap()
    }

    fn book(title: &str, kinds: &[ChapterKind]) -> BoundBook {
        let texts: Vec<_> = kinds.iter().map(|kind| (*kind, "Testo.\n")).collect();
        BoundBook {
            title: title.to_owned(),
            manuscript: pages(&texts),
        }
    }

    /// The kind, the number and the title of every page of the volume.
    fn names(text: &BoundText) -> Vec<(ChapterKind, Option<usize>, Option<&str>)> {
        let names = text.names.iter();
        names
            .map(|(role, title)| (role.kind, role.number, title.as_deref()))
            .collect()
    }

    const PARTS: Numbering = Numbering {
        parts: true,
        continuous: false,
    };

    #[test]
    fn each_book_is_a_part_and_starts_again_from_one() {
        let own = pages(&[
            (Copyright, "© Elisa\n"),
            (Epigraph, ""),
            (AboutTheAuthor, "Vive.\n"),
        ]);
        let books = [
            book("Il ponte", &[Contents, Prologue, Chapter, Chapter]),
            book("Le maree", &[Chapter]),
        ];

        let text = bind(&own, 2, &books, PARTS).unwrap();

        assert_eq!(
            names(&text),
            [
                (Copyright, None, None),
                (Contents, None, None),
                (Part, Some(1), Some("Il ponte")),
                (Prologue, None, None),
                (Chapter, Some(1), None),
                (Chapter, Some(2), None),
                (Part, Some(2), Some("Le maree")),
                (Chapter, Some(1), None),
                (AboutTheAuthor, None, None),
            ]
        );
        assert!(text.names[7].0.is_alone);
        assert_eq!(text.manuscript.chapters().len(), text.names.len());
        assert_eq!(text.manuscript.chapters()[3].kind(), UnnumberedChapter);
    }

    #[test]
    fn chapters_can_be_counted_through_the_whole_volume() {
        let own = pages(&[(Contents, "")]);
        let books = [
            book("Uno", &[Chapter, Chapter]),
            book("Due", &[Chapter]),
            book("Tre", &[Chapter]),
        ];
        let numbering = Numbering {
            parts: false,
            continuous: true,
        };
        let text = bind(&own, 1, &books, numbering).unwrap();
        let numbers: Vec<_> = names(&text).iter().map(|name| name.1).collect();
        assert_eq!(numbers, [None, Some(1), Some(2), Some(3), Some(4)]);

        // Without Parts and numbers a story of one chapter is announced by its title.
        let numbering = Numbering {
            parts: false,
            continuous: false,
        };
        let text = bind(&own, 1, &books, numbering).unwrap();
        let titles: Vec<_> = names(&text).iter().map(|name| name.2).collect();
        assert_eq!(titles, [None, None, None, Some("Due"), Some("Tre")]);
    }

    #[test]
    fn the_prose_of_each_book_stands_where_its_author_put_it() {
        let mut left = book("Uno", &[Chapter, Dedication]);
        left.manuscript = left.manuscript.aligned(Alignment::Left);
        let books = [left, book("Due", &[Chapter])];
        let text = bind(&pages(&[(Contents, "")]), 1, &books, PARTS).unwrap();
        let stands = |page: usize| {
            let page = text.manuscript.chapters()[page].clone();
            match &page.body().blocks()[0] {
                Block::Paragraph(own) => own
                    .style()
                    .alignment_on(page.kind(), text.manuscript.alignment()),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(stands(2), Alignment::Left);
        assert_eq!(stands(3), Alignment::Center, "a dedication keeps its place");
        assert_eq!(stands(5), Alignment::Justify);
    }

    #[test]
    fn the_same_book_twice_is_there_twice_and_no_book_is_no_volume() {
        let one = book("Uno", &[Chapter]);
        let own = pages(&[(Copyright, "")]);
        let text = bind(&own, 1, &[one.clone(), one], PARTS).unwrap();
        assert_eq!(text.names.len(), 5);
        assert!(bind(&own, 1, &[], PARTS).is_err());
    }

    #[test]
    fn the_books_stand_where_a_publisher_puts_them_until_the_author_moves_a_page() {
        let kinds = [Copyright, Prologue, Epilogue, AboutTheAuthor];
        let pages: Vec<_> = kinds.map(|kind| (Uuid::new_v4(), kind)).to_vec();
        assert_eq!(BooksPlace::Usual.index(&pages), 2);
        assert_eq!(BooksPlace::Last.index(&pages), 4);
        assert_eq!(BooksPlace::at(1, &pages), BooksPlace::Before(pages[1].0));
        assert_eq!(BooksPlace::at(1, &pages).index(&pages), 1);
        assert_eq!(BooksPlace::at(4, &pages), BooksPlace::Last);
        assert_eq!(BooksPlace::Before(Uuid::nil()).index(&pages), 2);
    }

    #[test]
    fn a_new_page_goes_to_its_side_of_the_books() {
        let pages = [Copyright, AboutTheAuthor];
        assert_eq!(place_of_new(Dedication, &pages, 1), (1, 2));
        assert_eq!(place_of_new(Prologue, &pages, 1), (1, 2));
        assert_eq!(place_of_new(Epilogue, &pages, 1), (1, 1));
        assert_eq!(place_of_new(Acknowledgments, &pages, 1), (1, 1));
        assert_eq!(place_of_new(UnnumberedChapter, &pages, 1), (1, 1));
        assert_eq!(place_of_new(Epigraph, &[], 0), (0, 1));
    }

    #[test]
    fn the_outline_has_the_pages_around_the_books() {
        use Entry::*;
        assert_eq!(
            outline(3, 1, 2),
            [Page(0), Book(0), Book(1), Page(1), Page(2)]
        );
    }
}
