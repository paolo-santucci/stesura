//! The kinds of page a book is made of, how they are numbered and where a new
//! one goes (DOC-04, DOC-05).
//!
//! A page of any kind is an entry of the chapter list with its own file, so a
//! move, an Undo or a cut treats all of them alike. What differs is decided
//! here, from the kind alone: whether its words are the story, whether it is
//! numbered, and the place the application proposes for it. The number is never
//! stored.

use serde::{Deserialize, Serialize};

/// What a page of the book is; stored in the manifest under `kind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChapterKind {
    /// A numbered chapter.
    #[default]
    Chapter,
    UnnumberedChapter,
    /// The page that opens a Part. Parts have their own numbers.
    Part,
    Prologue,
    Epilogue,
    Copyright,
    Dedication,
    Epigraph,
    /// The list of the chapters. It is generated, so its page holds no text.
    Contents,
    Acknowledgments,
    AboutTheAuthor,
    /// The whole of a screenplay, the only page of its book (SCR-01).
    Screenplay,
}

/// Where in the book the pages of a kind belong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageGroup {
    /// Chapters and what is told like one, and the Parts that hold them.
    Story,
    Front,
    Back,
}

impl ChapterKind {
    /// Every kind of page an author adds to a book, in the order in which pages of a
    /// group follow each other. A screenplay is not one of them.
    pub const ALL: [Self; 11] = [
        Self::Chapter,
        Self::UnnumberedChapter,
        Self::Part,
        Self::Prologue,
        Self::Epilogue,
        Self::Copyright,
        Self::Dedication,
        Self::Epigraph,
        Self::Contents,
        Self::Acknowledgments,
        Self::AboutTheAuthor,
    ];

    #[must_use]
    pub const fn group(self) -> PageGroup {
        match self {
            Self::Chapter
            | Self::UnnumberedChapter
            | Self::Part
            | Self::Prologue
            | Self::Epilogue
            | Self::Screenplay => PageGroup::Story,
            Self::Copyright | Self::Dedication | Self::Epigraph | Self::Contents => {
                PageGroup::Front
            }
            Self::Acknowledgments | Self::AboutTheAuthor => PageGroup::Back,
        }
    }

    /// Whether the page tells the story: its words count for the book and the
    /// goals (GOA-01), and it looks and behaves like a chapter.
    #[must_use]
    pub const fn tells_story(self) -> bool {
        matches!(
            self,
            Self::Chapter
                | Self::UnnumberedChapter
                | Self::Prologue
                | Self::Epilogue
                | Self::Screenplay
        )
    }

    /// Whether the text of the page stands in the middle of its lines.
    #[must_use]
    pub const fn is_centred(self) -> bool {
        matches!(self, Self::Dedication | Self::Epigraph)
    }

    /// The key of the kind, in the manifest and wherever a kind is a word.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Chapter => "chapter",
            Self::UnnumberedChapter => "unnumbered-chapter",
            Self::Part => "part",
            Self::Prologue => "prologue",
            Self::Epilogue => "epilogue",
            Self::Copyright => "copyright",
            Self::Dedication => "dedication",
            Self::Epigraph => "epigraph",
            Self::Contents => "contents",
            Self::Acknowledgments => "acknowledgments",
            Self::AboutTheAuthor => "about-the-author",
            Self::Screenplay => "screenplay",
        }
    }

    /// The place of the kind among those of its group.
    fn rank(self) -> usize {
        Self::ALL.iter().position(|kind| *kind == self).unwrap_or(0)
    }
}

/// What a page is in its book: its kind, and what follows from its neighbours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PageRole {
    pub kind: ChapterKind,
    /// The number of a chapter or of a Part, from 1. `None` for every other kind.
    pub number: Option<usize>,
    /// The page is the whole story: a chapter with no other to tell it from,
    /// which is announced by its title or not at all (DOC-05, TIT-06).
    pub is_alone: bool,
}

/// The role of each page of a book whose pages have `kinds`, in order.
///
/// Chapters and Parts are counted apart. With `restart_by_part` the first
/// chapter of every Part is number 1.
#[must_use]
pub fn page_roles(
    kinds: impl IntoIterator<Item = ChapterKind>,
    restart_by_part: bool,
) -> Vec<PageRole> {
    let (mut chapters, mut parts) = (0, 0);
    let mut roles: Vec<PageRole> = Vec::new();
    for kind in kinds {
        let number = match kind {
            ChapterKind::Chapter => {
                chapters += 1;
                Some(chapters)
            }
            ChapterKind::Part => {
                parts += 1;
                if restart_by_part {
                    chapters = 0;
                }
                Some(parts)
            }
            _ => None,
        };
        roles.push(PageRole {
            kind,
            number,
            is_alone: false,
        });
    }
    let is_story = |role: &&mut PageRole| role.kind.group() == PageGroup::Story;
    let mut story = roles.iter_mut().filter(is_story);
    if let (Some(only), None) = (story.next(), story.next()) {
        only.is_alone = only.kind == ChapterKind::Chapter;
    }
    roles
}

/// The index at which the application puts a new page of `kind` in a book of
/// `pages`, when the author is on the page at `caret` (bible 6.3).
///
/// A chapter goes after the page of the author and a Part before it. Every other
/// kind has its own place: the pages at the front and at the back in their
/// usual order, a prologue before the story, an epilogue after it. The author can
/// move the page anywhere afterwards.
#[must_use]
pub fn place_for(kind: ChapterKind, pages: &[ChapterKind], caret: usize) -> usize {
    let in_group = |group| move |page: &&ChapterKind| page.group() == group;
    // The pages at the front that are still together at the start of the book,
    // and those at the back that are still together at its end.
    let front = pages.iter().take_while(in_group(PageGroup::Front)).count();
    let back = pages.iter().rev();
    let back = pages.len() - back.take_while(in_group(PageGroup::Back)).count();
    let after_ranked = |from: usize, pages: &[ChapterKind]| {
        let before = pages.iter().rposition(|page| page.rank() <= kind.rank());
        from + before.map_or(0, |index| index + 1)
    };
    match kind {
        // From a page at the front or at the back, the nearest place in the story.
        ChapterKind::Chapter | ChapterKind::UnnumberedChapter => {
            (caret + 1).clamp(front, back.max(front))
        }
        // It is alone in its book.
        ChapterKind::Screenplay => 0,
        ChapterKind::Part => caret.clamp(front, back.max(front)),
        ChapterKind::Prologue => {
            let is_prologue = |page: &&ChapterKind| **page == ChapterKind::Prologue;
            front + pages[front..].iter().take_while(is_prologue).count()
        }
        ChapterKind::Epilogue => back.max(front),
        ChapterKind::Copyright
        | ChapterKind::Dedication
        | ChapterKind::Epigraph
        | ChapterKind::Contents => after_ranked(0, &pages[..front]),
        ChapterKind::Acknowledgments | ChapterKind::AboutTheAuthor => {
            after_ranked(back, &pages[back..])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ChapterKind::*;
    use super::*;

    fn numbers(kinds: &[ChapterKind], restart: bool) -> Vec<Option<usize>> {
        let roles = page_roles(kinds.iter().copied(), restart);
        roles.iter().map(|role| role.number).collect()
    }

    #[test]
    fn only_chapters_and_parts_are_numbered_each_on_their_own() {
        let kinds = [
            Dedication,
            Prologue,
            Part,
            Chapter,
            UnnumberedChapter,
            Chapter,
            Part,
            Chapter,
            Epilogue,
        ];
        let (one, two, three) = (Some(1), Some(2), Some(3));
        assert_eq!(
            numbers(&kinds, false),
            [None, None, one, one, None, two, two, three, None]
        );
        assert_eq!(
            numbers(&kinds, true),
            [None, None, one, one, None, two, two, one, None]
        );
    }

    #[test]
    fn a_chapter_is_alone_only_while_it_is_the_whole_story() {
        let alone = |kinds: &[ChapterKind]| {
            let roles = page_roles(kinds.iter().copied(), false);
            roles.iter().any(|role| role.is_alone)
        };
        assert!(alone(&[Chapter]));
        assert!(alone(&[Dedication, Chapter, AboutTheAuthor]));
        assert!(!alone(&[Chapter, Chapter]));
        assert!(!alone(&[Prologue, Chapter]));
        assert!(!alone(&[Part, Chapter]));
        assert!(!alone(&[UnnumberedChapter]));
    }

    #[test]
    fn the_words_of_the_story_are_those_of_the_four_kinds_that_tell_it() {
        let story: Vec<_> = ChapterKind::ALL
            .into_iter()
            .filter(|kind| kind.tells_story())
            .collect();
        assert_eq!(story, [Chapter, UnnumberedChapter, Prologue, Epilogue]);
    }

    #[test]
    fn a_chapter_follows_the_page_of_the_author_and_a_part_precedes_it() {
        let pages = [Copyright, Chapter, Chapter, Chapter, Acknowledgments];
        assert_eq!(place_for(Chapter, &pages, 2), 3);
        assert_eq!(place_for(UnnumberedChapter, &pages, 2), 3);
        assert_eq!(place_for(Part, &pages, 2), 2);
        // From a page outside the story, the nearest place in it.
        assert_eq!(place_for(Chapter, &pages, 0), 1);
        assert_eq!(place_for(Part, &pages, 0), 1);
        assert_eq!(place_for(Chapter, &pages, 4), 4);
        assert_eq!(place_for(Part, &pages, 4), 4);
    }

    #[test]
    fn the_pages_at_the_front_and_at_the_back_keep_their_order() {
        let mut pages = vec![Chapter];
        for kind in [
            Contents,
            AboutTheAuthor,
            Copyright,
            Epigraph,
            Acknowledgments,
            Dedication,
            Epilogue,
            Prologue,
        ] {
            let index = place_for(kind, &pages, 0);
            pages.insert(index, kind);
        }
        assert_eq!(
            pages,
            [
                Copyright,
                Dedication,
                Epigraph,
                Contents,
                Prologue,
                Chapter,
                Epilogue,
                Acknowledgments,
                AboutTheAuthor,
            ]
        );
    }

    #[test]
    fn a_prologue_precedes_the_first_part_and_an_epilogue_follows_the_last() {
        let pages = [Dedication, Part, Chapter, Part];
        assert_eq!(place_for(Prologue, &pages, 2), 1);
        assert_eq!(place_for(Epilogue, &pages, 2), 4);
    }

    #[test]
    fn a_page_the_author_moved_does_not_attract_the_next_one() {
        let pages = [Chapter, Epigraph, Chapter, Acknowledgments, Chapter];
        assert_eq!(place_for(Contents, &pages, 0), 0);
        assert_eq!(place_for(AboutTheAuthor, &pages, 0), 5);
    }

    #[test]
    fn the_key_of_a_kind_is_the_one_the_manifest_reads() {
        #[derive(Deserialize)]
        struct Entry {
            kind: ChapterKind,
        }
        for kind in ChapterKind::ALL {
            let entry: Entry = toml::from_str(&format!("kind = \"{}\"", kind.key())).unwrap();
            assert_eq!(entry.kind, kind);
        }
    }
}
