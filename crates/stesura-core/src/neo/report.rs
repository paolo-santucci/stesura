//! What an import did, for the author to read and to compare with NEO.
//!
//! Only facts and numbers: the application words them.

use uuid::Uuid;

/// How many of something the source has, and how many arrived.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub in_neo: usize,
    pub here: usize,
}

impl Tally {
    #[must_use]
    pub fn matches(self) -> bool {
        self.in_neo == self.here
    }
}

/// The inventory of a book, on both sides. The two numbers are counted apart: those of
/// NEO in its files, the others in the new book after it was read back from disk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Inventory {
    /// The words of the story, counted on both sides by the rules of Stesura.
    pub words: Tally,
    /// The pages of the book, chapters and all others.
    pub pages: Tally,
    /// The sketches of chapters and sections, loose ones included.
    pub sketches: Tally,
    /// The notes pages, and the reminders that had no place in the text.
    pub notes: Tally,
    pub placeholders: Tally,
    pub darlings: Tally,
    pub loose_cards: Tally,
    pub snapshots: Tally,
}

impl Inventory {
    /// Whether everything arrived.
    #[must_use]
    pub fn matches(&self) -> bool {
        [
            self.words,
            self.pages,
            self.sketches,
            self.notes,
            self.placeholders,
            self.darlings,
            self.loose_cards,
            self.snapshots,
        ]
        .into_iter()
        .all(Tally::matches)
    }
}

/// Something about an imported book that the author should know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Remark {
    /// Pages whose file is missing, damaged or only in the cloud. They are empty here.
    MissingText { pages: Vec<String> },
    /// A list of NEO that cannot be read: its file name.
    UnreadableFile(String),
    /// Texts with something Stesura has no counterpart for. Their words are here, and
    /// the originals are kept.
    KeptFormatting { texts: usize },
    /// Pages in the folder of the book that the book does not list. Kept.
    UnlistedPages(usize),
    /// Reminders that no text shows; they are notes now.
    UnplacedReminders(usize),
    /// Reminders the author had resolved. Kept.
    ResolvedReminders(usize),
    /// Snapshots that lack the text of a chapter.
    IncompleteSnapshots(usize),
    /// The word goal and the words of each day are here.
    Goals,
    /// The same, counted in characters, which Stesura does not count. Kept.
    GoalsInCharacters,
    /// The pictures of the cover. Kept.
    CoverPictures,
    /// The subtitle and the name of the series. Kept.
    SubtitleOrSeries,
    /// Titles NEO kept and did not show, of pages such as a dedication. Kept.
    HiddenTitles(usize),
    /// The setup of the printed page and of the submission manuscript. Kept.
    PageSetup,
    /// The book is a page of a shelf NEO bound into one book.
    PageOfBoundShelf,
}

/// One imported book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookReport {
    pub id: Uuid,
    pub title: String,
    pub inventory: Inventory,
    pub remarks: Vec<Remark>,
}

/// Why a book of NEO is not a book here. The last three are kept whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetAside {
    /// It was imported before; the book here was not touched.
    AlreadyHere,
    /// Its folder is missing or nothing in it can be read.
    Unreadable,
    /// Its parts do not make a book of Stesura.
    NotConverted,
    /// Stesura cannot open screenplays yet.
    Screenplay,
    /// The cover of a shelf bound into one book: a picture without text.
    CoverOfBoundShelf,
}

/// What became of the words the author wants to write on a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DailyGoal {
    /// It is the goal of this library now.
    Taken(u32),
    /// This library has another goal, or NEO counted characters. Kept.
    Kept,
}

/// What an import did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub books: Vec<BookReport>,
    pub set_aside: Vec<(String, SetAside)>,
    /// How many words of the author the spelling now knows.
    pub personal_words: usize,
    /// The names of authors other than the one that signs the library. Kept.
    pub pen_names: usize,
    /// `None` when NEO has no daily goal, or this library has the same.
    pub daily_goal: Option<DailyGoal>,
    /// Shelves that NEO binds into one book. Their books are here, one by one.
    pub bound_shelves: Vec<String>,
    /// The author stopped it: the books after the last one were not looked at.
    pub is_stopped: bool,
}
