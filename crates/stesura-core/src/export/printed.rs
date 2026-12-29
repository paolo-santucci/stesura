//! The text of a publication as a reader gets it, for the formats that flow.
//!
//! This is the one place that decides what leaves the book (EXP-02, NOT-02): the
//! types here have no room for a placeholder, an anchor, the mark of a section or
//! the attributes of a span, so no writer can let one out by mistake. Notes and
//! Darlings are not part of a chapter and never get here.
//!
//! The PDF does not pass here: `composition` sets it for a page of a given size.

use super::publication::{ChapterHeading, Publication};
use crate::document::model::{
    Alignment, Block, ChapterDocument, Inline, Mark, Paragraph, ParagraphStyle,
};
use crate::page_kind::{ChapterKind, PageGroup};

/// A piece of a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Run {
    /// Never empty, and never beside another text.
    Text(String),
    /// Never empty. Its first and last character are not spaces.
    Marked(Mark, Vec<Run>),
    /// A footnote, where its number stands. The words may be none.
    Footnote { number: usize, words: Vec<Run> },
    /// Source this build does not understand, such as a link.
    Kept(String),
}

/// A piece of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Piece {
    Paragraph {
        /// Whether its first line is moved in: not the first of a page or scene, and
        /// not one the author wants flush.
        is_indented: bool,
        /// `None` for a paragraph that stands as those of its page usually do:
        /// justified, or in the middle of a dedication or an epigraph.
        alignment: Option<Alignment>,
        /// The alignment was chosen for this paragraph and not for the book.
        has_own_alignment: bool,
        runs: Vec<Run>,
    },
    /// The lines of a stanza.
    Verse(Vec<Vec<Run>>),
    SceneBreak,
    /// A LitRPG box: its lines are literal, spaces and blank lines included.
    GameBox(Vec<String>),
    /// Source this build does not understand, as it is in the file.
    Kept(Vec<String>),
}

/// A page with something on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Page {
    pub(super) kind: ChapterKind,
    /// As the settings announce it.
    pub(super) heading: ChapterHeading,
    /// The page belongs to the Part before it.
    pub(super) is_in_part: bool,
    pub(super) pieces: Vec<Piece>,
}

/// One line of the generated Contents, or of the list a reader shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry<'a> {
    /// The place of the page in the list it was made from.
    pub(super) page: usize,
    pub(super) text: &'a str,
    /// The entry stands under the Part before it.
    pub(super) is_nested: bool,
}

/// The pages of `publication` that have something to show, in order. An empty page
/// without a heading has a place in a printed book and none in a text that flows.
pub(super) fn pages(publication: &Publication) -> Vec<Page> {
    let chapters = publication.manuscript.chapters();
    debug_assert_eq!(chapters.len(), publication.headings.len());
    let headings = publication.headings.iter().map(Some);
    let mut footnotes = 0;
    let mut is_in_part = false;
    let mut pages = Vec::new();
    for (chapter, heading) in chapters.iter().zip(headings.chain(std::iter::repeat(None))) {
        let kind = chapter.kind();
        is_in_part = stands_in_part(kind, is_in_part);
        let page = Page {
            kind,
            heading: heading
                .map(|heading| heading.styled(publication.settings.headings))
                .unwrap_or_default(),
            is_in_part: is_in_part && is_held(kind),
            pieces: pieces(chapter, publication.manuscript.alignment(), &mut footnotes),
        };
        let has_heading = page.heading.number.is_some() || page.heading.title.is_some();
        if has_heading || !page.pieces.is_empty() || kind == ChapterKind::Contents {
            pages.push(page);
        }
    }
    pages
}

/// Whether the Part of a book is still open after a page of `kind`, when it was `before`.
/// A Part holds the chapters that follow it. The pages at the front of a book bound into a
/// volume come after its Part and before its chapters, and do not close it.
pub(super) fn stands_in_part(kind: ChapterKind, before: bool) -> bool {
    match kind {
        ChapterKind::Part => true,
        _ if is_held(kind) || kind.group() == PageGroup::Front => before,
        _ => false,
    }
}

/// Whether a Part holds pages of `kind`, which the Contents then sets under it.
pub(super) fn is_held(kind: ChapterKind) -> bool {
    matches!(kind, ChapterKind::Chapter | ChapterKind::UnnumberedChapter)
}

/// The Contents of `pages`: those with a heading, but for the pages at the front,
/// which a printed book does not list either.
pub(super) fn contents(pages: &[Page]) -> Vec<Entry<'_>> {
    let mut has_parent = false;
    let mut entries = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        if page.kind.group() == PageGroup::Front {
            continue;
        }
        let Some(text) = page.heading.bookmark.as_deref() else {
            continue;
        };
        entries.push(Entry {
            page: index,
            text,
            is_nested: page.is_in_part && has_parent,
        });
        has_parent |= !page.is_in_part;
    }
    entries
}

fn pieces(chapter: &ChapterDocument, book: Alignment, footnotes: &mut usize) -> Vec<Piece> {
    let mut pieces = Vec::new();
    // True until the first paragraph of the page or scene: it has no indent.
    let mut opens = true;
    for block in chapter.body().blocks() {
        let piece = match block {
            Block::Paragraph(source) => {
                let alignment = source.style().alignment_on(chapter.kind(), book);
                paragraph(source, chapter.kind(), alignment, opens, footnotes)
            }
            Block::Verse(verse) => {
                let lines = verse.lines().iter().map(|line| runs(line, footnotes));
                let lines: Vec<_> = lines.filter(|line| !is_blank(line)).collect();
                (!lines.is_empty()).then_some(Piece::Verse(lines))
            }
            Block::Litrpg(own) => Some(Piece::GameBox(own.lines().map(str::to_owned).collect())),
            Block::SectionBreak(_) => Some(Piece::SceneBreak),
            Block::Unknown(unknown) => {
                let lines = unknown.raw().trim_end().lines();
                Some(Piece::Kept(lines.map(str::to_owned).collect()))
            }
        };
        // A paragraph with nothing to print takes no space.
        let Some(piece) = piece else {
            continue;
        };
        opens = piece == Piece::SceneBreak;
        pieces.push(piece);
    }
    pieces
}

/// The paragraph `source` of a page of the kind `page`, whose lines stand as `alignment`.
fn paragraph(
    source: &Paragraph,
    page: ChapterKind,
    alignment: Alignment,
    opens: bool,
    footnotes: &mut usize,
) -> Option<Piece> {
    let runs = runs(source.content(), footnotes);
    let has_own_alignment = matches!(source.style(), ParagraphStyle::Aligned(_));
    let usual = ParagraphStyle::Flush.alignment_on(page, Alignment::default());
    (!is_blank(&runs)).then_some(Piece::Paragraph {
        is_indented: !opens && source.style() != ParagraphStyle::Flush && alignment.takes_indent(),
        alignment: (has_own_alignment || alignment != usual).then_some(alignment),
        has_own_alignment,
        runs,
    })
}

/// The printed runs of `content`.
fn runs(content: &[Inline], footnotes: &mut usize) -> Vec<Run> {
    let mut found = Vec::new();
    for inline in content {
        match inline {
            Inline::Text(text) => push(&mut found, Run::Text(text.clone())),
            Inline::Marked(mark, children) => {
                let children = runs(children, footnotes);
                push_marked(&mut found, *mark, children);
            }
            Inline::Span(_, children) => {
                for run in runs(children, footnotes) {
                    push(&mut found, run);
                }
            }
            Inline::Placeholder { .. } | Inline::Anchor(_) => {}
            Inline::Footnote(words) => {
                *footnotes += 1;
                let number = *footnotes;
                // A footnote holds no footnote, so the count stays as it is.
                let words = runs(words, footnotes);
                push(&mut found, Run::Footnote { number, words });
            }
            Inline::Unknown(unknown) => found.push(Run::Kept(unknown.raw().to_owned())),
        }
    }
    found
}

/// Adds `run`, joined to a text before it when both are text.
fn push(runs: &mut Vec<Run>, run: Run) {
    match (runs.last_mut(), run) {
        (Some(Run::Text(before)), Run::Text(text)) => before.push_str(&text),
        (_, run) => runs.push(run),
    }
}

/// Adds `children` in `mark`. What was taken out can leave a space at an end of the
/// marked words, where Markdown would not read the mark: it goes outside.
fn push_marked(runs: &mut Vec<Run>, mark: Mark, mut children: Vec<Run>) {
    let is_space = |c: char| c == ' ' || c == '\t';
    let mut before = String::new();
    if let Some(Run::Text(text)) = children.first_mut() {
        let words = text.trim_start_matches(is_space).to_owned();
        before = text[..text.len() - words.len()].to_owned();
        *text = words;
    }
    let mut after = String::new();
    if let Some(Run::Text(text)) = children.last_mut() {
        after = text.split_off(text.trim_end_matches(is_space).len());
    }
    children.retain(|run| *run != Run::Text(String::new()));
    if !before.is_empty() {
        push(runs, Run::Text(before));
    }
    match runs.last_mut() {
        _ if children.is_empty() => {}
        // Two that a placeholder kept apart.
        Some(Run::Marked(own, marked)) if *own == mark => {
            for child in children {
                push(marked, child);
            }
        }
        _ => runs.push(Run::Marked(mark, children)),
    }
    if !after.is_empty() {
        push(runs, Run::Text(after));
    }
}

/// Whether a reader would see nothing.
fn is_blank(runs: &[Run]) -> bool {
    runs.iter().all(|run| match run {
        Run::Text(text) => text.trim().is_empty(),
        Run::Marked(_, children) => is_blank(children),
        Run::Footnote { .. } | Run::Kept(_) => false,
    })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::document::model::ChapterDocument;
    use crate::manuscript::Manuscript;
    use crate::markdown::parse_body;
    use crate::page_style::{HeadingStyle, PageSettings};
    use uuid::Uuid;

    /// A page of a test book: its kind, its heading and its source.
    pub(in crate::export) type Source<'a> = (ChapterKind, ChapterHeading, &'a str);

    pub(in crate::export) fn heading(number: Option<&str>, title: Option<&str>) -> ChapterHeading {
        let words = [number, title];
        let words: Vec<&str> = words.into_iter().flatten().collect();
        ChapterHeading {
            bookmark: (!words.is_empty()).then(|| words.join(" – ")),
            number: number.map(str::to_owned),
            title: title.map(str::to_owned),
        }
    }

    pub(in crate::export) fn publication(pages: &[Source<'_>]) -> Publication {
        let chapters = pages.iter().map(|(kind, _, source)| {
            ChapterDocument::new(Uuid::new_v4(), None, parse_body(source)).of_kind(*kind)
        });
        Publication {
            id: Uuid::nil(),
            title: "Il ponte & l'\"acqua\"".to_owned(),
            author: Some("Anna <Rossi>".to_owned()),
            language: "it-IT".to_owned(),
            manuscript: Manuscript::new(chapters.collect()).unwrap(),
            headings: pages.iter().map(|page| page.1.clone()).collect(),
            settings: PageSettings::default(),
            has_title_page: true,
        }
    }

    /// A book with one of everything.
    pub(in crate::export) fn rich_book() -> Publication {
        use ChapterKind::*;
        let id = Uuid::from_u128(0xabc);
        let first = format!(
            "[]{{#s-{id}}}\n\nUno *due **tre*** e [sotto]{{.underline}}[chi parla?]{{#p-{id} .placeholder}} \
             ~~via~~^[Una *nota* \\[1\\].].[]{{#a-{id}}}\n\nDue < tre & \\*quattro\\*.\n\n***\n\n\
             Dopo.\n\n[Senza rientro.]{{.flush}}\n\n[Al centro]{{.center}}\n\n| Un verso^[Due.]\n| e un altro\n\n\
             ``` litrpg\nHP   10\n\n<forza>\n```\n\n> citato\n"
        );
        publication(&[
            (Dedication, heading(None, None), "A *te*.\n"),
            (Contents, heading(None, Some("Indice")), ""),
            (Prologue, heading(Some("Prologo"), None), "Prima.\n"),
            (Part, heading(Some("Parte I"), Some("Il mare")), ""),
            (
                Chapter,
                heading(Some("Capitolo uno"), Some("A & B")),
                &first,
            ),
            (
                Chapter,
                heading(Some("Capitolo due"), None),
                "Fine^[Tre.].\n",
            ),
            (Epilogue, heading(Some("Epilogo"), None), "Poi.\n"),
        ])
    }

    fn text(text: &str) -> Run {
        Run::Text(text.to_owned())
    }

    fn printed(source: &str) -> Vec<Piece> {
        let book = publication(&[(ChapterKind::Chapter, heading(None, None), source)]);
        pages(&book)
            .pop()
            .map(|page| page.pieces)
            .unwrap_or_default()
    }

    fn line(source: &str) -> Vec<Run> {
        match printed(source).pop() {
            Some(Piece::Paragraph { runs, .. }) => runs,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn what_a_placeholder_leaves_behind_is_joined() {
        let mark = format!("[chi?]{{#p-{} .placeholder}}", Uuid::new_v4());
        assert_eq!(line(&format!("a {mark}b")), [text("a b")]);
        let marked = |runs| Run::Marked(Mark::Emphasis, runs);
        assert_eq!(
            line(&format!("x *{mark} due* y")),
            [text("x  "), marked(vec![text("due")]), text(" y")]
        );
        assert_eq!(
            line(&format!("*due {mark}* y")),
            [marked(vec![text("due")]), text("  y")]
        );
        assert_eq!(line(&format!("*a*{mark}*b*")), [marked(vec![text("ab")])]);
        assert_eq!(line(&format!("a *{mark}* b")), [text("a  b")]);
        assert_eq!(printed(&mark), []);
    }

    #[test]
    fn only_the_first_paragraph_of_a_scene_has_no_indent() {
        let indents: Vec<bool> = printed(
            "Uno.\n\nDue.\n\n***\n\nTre.\n\n[Quattro.]{.flush}\n\n[Cinque.]{.right}\n\n[Sei.]{.left}\n",
        )
        .iter()
        .filter_map(|piece| match piece {
            Piece::Paragraph { is_indented, .. } => Some(*is_indented),
            _ => None,
        })
        .collect();
        assert_eq!(indents, [false, true, false, false, false, true]);
    }

    /// A book of one chapter and an epigraph, with its prose at the left.
    pub(in crate::export) fn left_book() -> Publication {
        let source =
            "Uno.\n\nDue.\n\n[Tre.]{.flush}\n\n[Quattro.]{.justify}\n\n[Cinque.]{.right}\n";
        let mut book = publication(&[
            (
                ChapterKind::Epigraph,
                heading(None, None),
                "Ada.\n\n[Bea.]{.right}\n",
            ),
            (ChapterKind::Chapter, heading(Some("Uno"), None), source),
        ]);
        book.manuscript = book.manuscript.aligned(Alignment::Left);
        book
    }

    #[test]
    fn the_alignment_of_the_book_is_that_of_its_plain_prose() {
        let set = |page: &Page| -> Vec<(Option<Alignment>, bool)> {
            let pieces = page.pieces.iter().map(|piece| match piece {
                Piece::Paragraph {
                    alignment,
                    is_indented,
                    ..
                } => (*alignment, *is_indented),
                other => panic!("{other:?}"),
            });
            pieces.collect()
        };
        let pages = pages(&left_book());
        assert_eq!(
            set(&pages[0]),
            [(None, false), (Some(Alignment::Right), false)]
        );
        assert_eq!(
            set(&pages[1]),
            [
                (Some(Alignment::Left), false),
                (Some(Alignment::Left), true),
                (None, false),
                (Some(Alignment::Justify), true),
                (Some(Alignment::Right), false),
            ]
        );
    }

    #[test]
    fn an_alignment_is_that_of_a_whole_paragraph_only() {
        let alignment = |source| match printed(source).pop() {
            Some(Piece::Paragraph { alignment, .. }) => alignment,
            other => panic!("{other:?}"),
        };
        assert_eq!(alignment("[a]{.center}"), Some(Alignment::Center));
        assert_eq!(alignment("[a]{.justify}"), Some(Alignment::Justify));
        assert_eq!(alignment("[a]{.center} b"), None);
        assert_eq!(alignment("[a]{.smallcaps}"), None);
    }

    #[test]
    fn a_box_gives_its_lines_and_other_source_stays_as_it_is() {
        assert_eq!(
            printed("```` litrpg\nHP   10\n\n``` x\n````\n"),
            [Piece::GameBox(vec![
                "HP   10".to_owned(),
                String::new(),
                "``` x".to_owned()
            ])]
        );
        assert_eq!(
            printed("```\ncodice\n```\n"),
            [Piece::Kept(vec![
                "```".to_owned(),
                "codice".to_owned(),
                "```".to_owned()
            ])]
        );
    }

    #[test]
    fn the_footnotes_are_counted_through_the_whole_book() {
        let mut numbers = Vec::new();
        for page in pages(&rich_book()) {
            for piece in page.pieces {
                let lines = match piece {
                    Piece::Paragraph { runs, .. } => vec![runs],
                    Piece::Verse(lines) => lines,
                    _ => continue,
                };
                numbers.extend(lines.concat().iter().filter_map(|run| match run {
                    Run::Footnote { number, .. } => Some(*number),
                    _ => None,
                }));
            }
        }
        assert_eq!(numbers, [1, 2, 3]);
    }

    #[test]
    fn the_contents_list_the_story_with_its_chapters_under_their_part() {
        let pages = pages(&rich_book());
        let entries: Vec<_> = contents(&pages)
            .into_iter()
            .map(|entry| (entry.page, entry.text.to_owned(), entry.is_nested))
            .collect();
        assert_eq!(
            entries,
            [
                (2, "Prologo".to_owned(), false),
                (3, "Parte I – Il mare".to_owned(), false),
                (4, "Capitolo uno – A & B".to_owned(), true),
                (5, "Capitolo due".to_owned(), true),
                (6, "Epilogo".to_owned(), false),
            ]
        );
    }

    #[test]
    fn a_page_with_nothing_on_it_is_left_out() {
        let book = publication(&[
            (ChapterKind::Dedication, heading(None, None), ""),
            (ChapterKind::Chapter, heading(Some("Uno"), None), ""),
        ]);
        assert_eq!(pages(&book).len(), 1);
    }

    #[test]
    fn a_title_alone_leaves_the_number_to_the_chapters_without_one() {
        let mut book = rich_book();
        book.settings.headings = HeadingStyle::TitleOnly;
        let pages = pages(&book);
        assert_eq!(pages[4].heading, heading(None, Some("A & B")));
        assert_eq!(pages[5].heading, heading(Some("Capitolo due"), None));
    }

    #[test]
    fn a_language_no_reader_knows_is_undetermined() {
        let tag = |language: &str| {
            let mut book = rich_book();
            book.language = language.to_owned();
            book.language_tag()
        };
        assert_eq!(tag("it_IT"), "it-IT");
        assert_eq!(tag("zh-Hant-TW"), "zh-Hant-TW");
        for unknown in ["", "italiano", "it-\"x"] {
            assert_eq!(tag(unknown), "und", "{unknown}");
        }
    }
}
