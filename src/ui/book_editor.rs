//! Per-book owner of the editing session, registry and applying guard.
//!
//! One [`BookEditor`] exists per open book (M6D-01). It holds the
//! [`EditingSession`], the chapter registry, the applying guard and the
//! handles to the page widgets; the interface keeps only the book id and never
//! holds a book of its own. Everything here lives on the GTK main thread
//! (M6D-02): the only other thread is the session's flush worker, which the
//! interface never sees, and there is no lock in the crate.
//!
//! # Borrow discipline (M6D-03)
//!
//! A function borrows the session or the registry for one call, moves the owned
//! result out, drops the borrow at the end of a visible block and only then
//! writes the buffer or a widget. Buffer writes emit signals that re-enter the
//! edit bridge, so a live borrow there would be the `BorrowMutError` of EC-22.
//! The accessors return the cells, never a guard, and no function here returns
//! a borrow. Every closure the editor hands out holds a [`Weak`] of it.
//!
//! # Consistency (M6D-10)
//!
//! The buffer must equal the session's projection (FR-12).
//! [`BookEditor::verify_full`] compares them in full and refills the buffer from
//! the session on a mismatch, with a toast. [`BookEditor::verify_edit`] is the
//! check after one applied edit: the full comparison in debug builds and at
//! structural events, and in release builds a comparison of the touched
//! chapters' lengths and of the buffer's total. The decisions
//! ([`verify_texts`], [`verify_touched`]) are pure; the counters of
//! [`ConsistencyStats`] are kept in release builds too, for the smoke.
#![allow(dead_code)] // Wired by the bridge, action and window tasks of M6.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gettextrs::gettext;
use gtk::prelude::*;
use stesura_core::editing_session::{ChangeReport, EditingSession, StorageFailure};
use stesura_core::manuscript::ChapterLayout;
use stesura_core::storage::Library;
use stesura_core::Result;
use uuid::Uuid;

use super::book_pane::BookPane;
use super::book_pane::{Chapter, Snapshot};
use super::buffer_render::{self, RenderTarget};
use super::chapter_heads::ChapterHeads;
use super::chapter_registry::{ChapterRegistry, ChapterTally};
use super::corner_status::{CornerText, SaveState};
use super::error_text;
use super::flush_pump::{FlushPump, FlushSnapshot};
use super::manuscript_view::ManuscriptView;
use super::margin_pane::MarginPane;
use super::project_window::ProjectPage;
use super::save_banner::SaveBanner;

/// How the buffer and the projection disagree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mismatch {
    /// The scalar counts differ.
    Length,
    /// The counts are equal and the text is not.
    Text,
}

/// The decision of a comparison: keep the buffer or refill it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verification {
    /// The buffer equals the projection.
    Consistent,
    /// The buffer must be refilled from the session, and the author told.
    Refill(Mismatch),
}

/// Compares the buffer's text with the projection's, in Unicode scalars.
///
/// The length is judged first, so the report says which kind of drift it was;
/// both outcomes refill.
pub(super) fn verify_texts(buffer: &str, projection: &str) -> Verification {
    if buffer.chars().count() != projection.chars().count() {
        return Verification::Refill(Mismatch::Length);
    }
    if buffer != projection {
        return Verification::Refill(Mismatch::Text);
    }
    Verification::Consistent
}

/// The length of one touched chapter as the registry and the session hold it.
/// `None` means that side does not know the chapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ChapterLengths {
    pub(super) chapter: Uuid,
    pub(super) registry: Option<usize>,
    pub(super) session: Option<usize>,
}

/// The per-edit check of release builds: every touched chapter has the same
/// length in the registry and in the session, and the buffer holds as many
/// scalars as the registry's spans add up to.
pub(super) fn verify_touched(
    touched: &[ChapterLengths],
    buffer_chars: usize,
    registry_total: usize,
) -> Verification {
    for chapter in touched {
        let agree = matches!(
            (chapter.registry, chapter.session),
            (Some(registry), Some(session)) if registry == session
        );
        if !agree {
            return Verification::Refill(Mismatch::Length);
        }
    }
    if buffer_chars != registry_total {
        return Verification::Refill(Mismatch::Length);
    }
    Verification::Consistent
}

/// What the counters held at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct StatsSnapshot {
    /// Full buffer-against-projection comparisons.
    pub(super) full_compares: usize,
    /// Per-edit comparisons of touched chapters.
    pub(super) edit_checks: usize,
    /// Refills of the buffer from the session.
    pub(super) refills: usize,
    /// Edits the bridge refused or dropped.
    pub(super) dropped_edits: usize,
}

/// The consistency counters. They are plain cells, kept in release builds so
/// the smoke can assert them (M6D-10).
#[derive(Debug, Default)]
pub(super) struct ConsistencyStats {
    full_compares: Cell<usize>,
    edit_checks: Cell<usize>,
    refills: Cell<usize>,
    dropped_edits: Cell<usize>,
}

impl ConsistencyStats {
    /// Counts one full comparison.
    pub(super) fn note_full_compare(&self) {
        self.full_compares.set(self.full_compares.get() + 1);
    }

    /// Counts one per-edit comparison.
    pub(super) fn note_edit_check(&self) {
        self.edit_checks.set(self.edit_checks.get() + 1);
    }

    /// Counts one refill of the buffer.
    pub(super) fn note_refill(&self) {
        self.refills.set(self.refills.get() + 1);
    }

    /// Counts one edit that was refused or dropped.
    pub(super) fn note_dropped_edit(&self) {
        self.dropped_edits.set(self.dropped_edits.get() + 1);
    }

    /// The counters now.
    pub(super) fn snapshot(&self) -> StatsSnapshot {
        StatsSnapshot {
            full_compares: self.full_compares.get(),
            edit_checks: self.edit_checks.get(),
            refills: self.refills.get(),
            dropped_edits: self.dropped_edits.get(),
        }
    }
}

/// The cloned widget handles of the page, and the toast sink of its window.
///
/// Cloning a handle shares the widget, so the struct holds no `RefCell`.
pub(super) struct Page {
    pub(super) project: ProjectPage,
    pub(super) view: ManuscriptView,
    pub(super) book_pane: BookPane,
    pub(super) margin_pane: MarginPane,
    pub(super) banner: SaveBanner,
    /// Shows one translated message as a toast.
    pub(super) toast: Rc<dyn Fn(&str)>,
}

/// A close the flush did not allow. The editor is handed back, still holding
/// its session and the unsaved text, and the banner shows the failure.
pub(super) struct CloseBlocked {
    /// What the closing flush reported.
    pub(super) failure: StorageFailure,
    /// The editor, still usable.
    pub(super) editor: Rc<BookEditor>,
}

/// Where the caret is, for the chrome.
struct CaretPlace {
    chapter: Uuid,
    /// One-based line of the caret within its chapter.
    line: usize,
}

/// The owner of one open book.
pub(super) struct BookEditor {
    /// The id of the book; all the interface keeps of it.
    pub(super) id: Uuid,
    /// Shared with the flush pump, which polls it through the same cell.
    session: Rc<RefCell<EditingSession>>,
    registry: RefCell<ChapterRegistry>,
    /// True while `buffer_render` writes; the bridge returns at once.
    applying: Cell<bool>,
    stats: ConsistencyStats,
    page: Page,
    heads: RefCell<ChapterHeads>,
    pump: Rc<FlushPump<EditingSession>>,
    /// The save state the live region last announced.
    announced: Cell<SaveState>,
}

impl BookEditor {
    /// Opens book `id` of `library`: creates the session, fills the page
    /// through [`buffer_render::fill`], builds the registry and arms the flush pump.
    ///
    /// `page.view`'s buffer must use the tag table of
    /// [`format_tags`](super::format_tags), or the fill cannot tag the text.
    ///
    /// # Errors
    /// Those of [`EditingSession::open`], including
    /// [`Error::RecoveryRequired`](stesura_core::Error::RecoveryRequired), and
    /// [`Error::InvalidLocation`](stesura_core::Error::InvalidLocation) when a layout
    /// cannot be read. Nothing is shown on the page then.
    pub(super) fn open(
        library: Library,
        id: Uuid,
        page: Page,
        heads: ChapterHeads,
    ) -> Result<Rc<Self>> {
        let session = EditingSession::open(library, id)?;
        let tally = ChapterTally::from_manuscript(session.manuscript());
        let layouts = chapter_layouts(&session)?;
        let session = Rc::new(RefCell::new(session));

        let editor = Rc::new_cyclic(|weak: &Weak<BookEditor>| {
            let weak = weak.clone();
            let pump = FlushPump::new(
                session.clone(),
                Rc::new(move |snapshot: FlushSnapshot| {
                    let Some(editor) = weak.upgrade() else {
                        return;
                    };
                    editor.show_flush(&snapshot);
                }),
            );
            BookEditor {
                id,
                session: session.clone(),
                registry: RefCell::new(ChapterRegistry::new(tally)),
                applying: Cell::new(false),
                stats: ConsistencyStats::default(),
                page,
                heads: RefCell::new(heads),
                pump,
                announced: Cell::new(SaveState::Saved),
            }
        });

        editor.fill(&layouts);
        let buffer = editor.page.view.buffer();
        buffer.place_cursor(&buffer.start_iter());
        editor.refresh_chrome();
        editor.pump.rearm();
        Ok(editor)
    }

    /// The session cell. Callers borrow it for one call, in a visible block.
    pub(super) fn session(&self) -> &Rc<RefCell<EditingSession>> {
        &self.session
    }

    /// The registry cell, with the same rule as [`BookEditor::session`].
    pub(super) fn registry(&self) -> &RefCell<ChapterRegistry> {
        &self.registry
    }

    /// The applying guard.
    pub(super) fn applying(&self) -> &Cell<bool> {
        &self.applying
    }

    /// The consistency counters.
    pub(super) fn stats(&self) -> &ConsistencyStats {
        &self.stats
    }

    /// The manuscript view.
    pub(super) fn view(&self) -> &ManuscriptView {
        &self.page.view
    }

    /// The window page the editor drives.
    pub(super) fn page(&self) -> &Page {
        &self.page
    }

    /// The flush pump; `rearm` it after every state-changing session call.
    pub(super) fn pump(&self) -> &Rc<FlushPump<EditingSession>> {
        &self.pump
    }

    /// Writes `layouts` into the buffer and moves the chapter marks of the view.
    ///
    /// The registry is rebuilt first from the session, after the marks of the
    /// earlier fill are deleted; `fill` itself holds no borrow while it writes.
    fn fill(&self, layouts: &[ChapterLayout]) {
        let buffer = self.page.view.buffer();
        let stale: Vec<gtk::TextMark> = {
            let registry = self.registry.borrow();
            let mut marks = Vec::new();
            for (chapter, _) in registry.tally().spans().chapters() {
                marks.extend(registry.view(chapter).map(|view| view.start.clone()));
            }
            marks
        };
        for mark in &stale {
            buffer.delete_mark(mark);
        }
        let tally = ChapterTally::from_manuscript(self.session.borrow().manuscript());
        *self.registry.borrow_mut() = ChapterRegistry::new(tally);

        let target = RenderTarget {
            view: self.page.view.upcast_ref::<gtk::TextView>(),
            applying: &self.applying,
            registry: &self.registry,
        };
        buffer_render::fill(&target, layouts);
        self.page.view.buffer_applied();
    }

    /// Refills the buffer from the session and keeps the caret where it was,
    /// clamped to the new text.
    fn refill(&self) -> Result<()> {
        let layouts = chapter_layouts(&self.session.borrow())?;
        let buffer = self.page.view.buffer();
        let caret = buffer.cursor_position();
        self.fill(&layouts);
        let restored = buffer.iter_at_offset(caret.min(buffer.char_count()));
        buffer.place_cursor(&restored);
        Ok(())
    }

    /// Refills after a mismatch, counts it, tells the author and redraws the
    /// chrome. A refill that cannot be built is reported with its own wording.
    fn recover(&self) {
        self.stats.note_refill();
        let notice = match self.refill() {
            Ok(()) => gettext("The page was refreshed to match your text."),
            Err(error) => error_text::message(&error),
        };
        (self.page.toast)(&notice);
        self.refresh_chrome();
    }

    /// Compares the whole buffer with the session's projection (M6D-10).
    ///
    /// Returns `true` when they were equal. On a mismatch the buffer is
    /// refilled from the session, a toast says so, and the result is `false`;
    /// the page is consistent afterwards in both cases. O(book).
    pub(super) fn verify_full(&self) -> bool {
        let projection = self.session.borrow().manuscript().project().text;
        let buffer = self.page.view.buffer();
        let shown = buffer.slice(&buffer.start_iter(), &buffer.end_iter(), true);
        self.stats.note_full_compare();
        match verify_texts(shown.as_str(), &projection) {
            Verification::Consistent => true,
            Verification::Refill(_) => {
                self.recover();
                false
            }
        }
    }

    /// The check after one applied edit; `true` when nothing had to be refilled.
    ///
    /// Debug builds and structural reports compare in full. Release builds
    /// compare, for each touched chapter, its length in the registry with the
    /// session's, and the buffer's scalar count with the registry total
    /// (O(touched chapters)).
    pub(super) fn verify_edit(&self, report: &ChangeReport) -> bool {
        if cfg!(debug_assertions) || report.structure_changed {
            return self.verify_full();
        }
        self.stats.note_edit_check();
        let mut touched: Vec<ChapterLengths> = Vec::with_capacity(report.chapters.len());
        let registry_total = {
            let registry = self.registry.borrow();
            let session = self.session.borrow();
            let spans = registry.tally().spans();
            for change in &report.chapters {
                if touched.iter().any(|seen| seen.chapter == change.chapter) {
                    continue;
                }
                touched.push(ChapterLengths {
                    chapter: change.chapter,
                    registry: spans.span(change.chapter).map(|range| range.len()),
                    session: session.manuscript().chapter_len(change.chapter).ok(),
                });
            }
            spans.len()
        };
        let buffer_chars = usize::try_from(self.page.view.buffer().char_count()).unwrap_or(0);
        match verify_touched(&touched, buffer_chars, registry_total) {
            Verification::Consistent => true,
            Verification::Refill(_) => {
                self.recover();
                false
            }
        }
    }

    /// Where the caret is, from the buffer and the registry. A caret the
    /// registry cannot place (the two disagree) is reported in the first
    /// chapter, and the next `verify_full` repairs the page.
    fn caret_place(&self) -> Option<CaretPlace> {
        let buffer = self.page.view.buffer();
        let offset = usize::try_from(buffer.cursor_position()).unwrap_or(0);
        let caret_line = buffer.iter_at_offset(buffer.cursor_position()).line();
        let (chapter, start_mark) = {
            let registry = self.registry.borrow();
            let located = registry.tally().spans().position(offset);
            let chapter = match located {
                Ok(position) => position.chapter,
                Err(_) => registry.tally().spans().chapters().next()?.0,
            };
            (
                chapter,
                registry.view(chapter).map(|view| view.start.clone()),
            )
        };
        let start_line = match start_mark {
            Some(mark) => buffer.iter_at_mark(&mark).line(),
            None => caret_line,
        };
        let line = usize::try_from(caret_line - start_line).unwrap_or(0) + 1;
        Some(CaretPlace { chapter, line })
    }

    /// Updates the corner status and the banner from the flush state, and
    /// announces a save error once (FR-52).
    ///
    /// This is the part of the chrome that follows every poll of the pump.
    fn refresh_status(&self) {
        let (flush, caret_title, book_title) = {
            let session = self.session.borrow();
            let manifest = session.manifest();
            let place = self.caret_place();
            let title = place.as_ref().and_then(|place| {
                manifest
                    .chapters
                    .iter()
                    .find(|chapter| chapter.id == place.chapter)
                    .and_then(|chapter| chapter.title.clone())
            });
            (
                session.flush_state().clone(),
                (place, title),
                manifest.book.title.clone(),
            )
        };
        let (place, title) = caret_title;
        let total_words = self.registry.borrow().tally().total_words();
        let state = SaveState::from(&flush);
        let line = place.as_ref().map_or(1, |place| place.line);
        let text = CornerText::new(
            title.as_deref().filter(|title| !title.is_empty()),
            line,
            u64::try_from(total_words).unwrap_or(u64::MAX),
            state,
        );
        self.page.project.set_book_title(&book_title);
        self.page.project.set_status(&text);
        self.page.banner.show_state(&flush);
        let previous = self.announced.replace(state);
        if let Some(message) = super::corner_status::announcement(previous, state) {
            self.page.project.announce(&message);
        }
    }

    /// Updates the panes, the chapter heads, the view's chapter marks, the
    /// corner status and the banner from one snapshot of the book.
    pub(super) fn refresh_chrome(&self) {
        // One read of the session and the registry; every borrow ends here.
        let titles: Vec<(Uuid, Option<String>)> = self
            .session
            .borrow()
            .manifest()
            .chapters
            .iter()
            .map(|chapter| (chapter.id, chapter.title.clone()))
            .collect();
        let (rows, marks) = {
            let mut registry = self.registry.borrow_mut();
            let mut rows = Vec::with_capacity(titles.len());
            let mut marks = Vec::with_capacity(titles.len());
            for (id, title) in &titles {
                if let Some(view) = registry.view_mut(*id) {
                    view.title.clone_from(title);
                    marks.push(view.start.clone());
                }
                rows.push(Chapter {
                    id: *id,
                    title: title.clone().unwrap_or_default(),
                    words: registry.tally().words(*id).unwrap_or(0),
                });
            }
            (rows, marks)
        };
        let place = self.caret_place();
        let caret = place.as_ref().map_or_else(
            || titles.first().map_or(Uuid::nil(), |(id, _)| *id),
            |place| place.chapter,
        );
        let caret_row = rows.iter().find(|row| row.id == caret);
        let margin = caret_row.map(|row| (row.title.clone(), row.words));

        // Borrows are gone: widgets may emit signals now.
        self.heads.borrow_mut().set_titles(&titles);
        self.page.view.set_chapter_starts(marks);
        self.page.book_pane.refresh(&Snapshot {
            chapters: rows,
            caret,
        });
        let (margin_title, margin_words) = margin.unwrap_or_default();
        self.page.margin_pane.refresh(&margin_title, margin_words);
        self.refresh_status();
    }

    /// The pump's callback: the flush state changed.
    fn show_flush(&self, _snapshot: &FlushSnapshot) {
        self.refresh_status();
    }

    /// Ends the editor after the pump reported `Clean`.
    ///
    /// The buffer is compared in full once more, the open Undo group is closed
    /// and the session is flushed; the flush returns at once because the text
    /// is already durable. When it succeeds the editor and its session drop
    /// with the last `Rc`, and the session's drop joins the flush worker.
    ///
    /// The session is flushed in place rather than consumed by
    /// `EditingSession::close`, because the flush pump shares its cell and a
    /// failed close must leave a usable editor.
    ///
    /// # Errors
    /// [`CloseBlocked`] with the [`StorageFailure`] of the flush and the
    /// editor, which keeps the unsaved text; the banner shows the failure and
    /// the pump retries as its state allows.
    pub(super) fn close(self: Rc<Self>) -> std::result::Result<(), CloseBlocked> {
        self.verify_full();
        let flushed = {
            let mut session = self.session.borrow_mut();
            session.close_group();
            session.flush_and_wait()
        };
        match flushed {
            Ok(()) => Ok(()),
            Err(failure) => {
                self.refresh_status();
                self.pump.rearm();
                Err(CloseBlocked {
                    failure,
                    editor: self,
                })
            }
        }
    }
}

/// The layout of every chapter of `session`, in book order.
fn chapter_layouts(session: &EditingSession) -> Result<Vec<ChapterLayout>> {
    let manuscript = session.manuscript();
    let mut layouts = Vec::with_capacity(manuscript.chapters().len());
    for chapter in manuscript.chapters() {
        layouts.push(manuscript.chapter_layout(chapter.id())?);
    }
    Ok(layouts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::book_pane::{BookPane, Callbacks};
    use crate::ui::format_tags::{build_tag_table, TagMetrics};
    use crate::ui::page_theme::PageTheme;
    use stesura_core::editing_session::{EditOutcome, EditSource, TextEdit};
    use stesura_core::manuscript::Position;

    #[test]
    fn stats_start_at_zero_and_count_each_event_once() {
        let stats = ConsistencyStats::default();
        assert_eq!(stats.snapshot(), StatsSnapshot::default());
        stats.note_full_compare();
        stats.note_full_compare();
        stats.note_edit_check();
        stats.note_refill();
        stats.note_dropped_edit();
        let seen = stats.snapshot();
        assert_eq!(
            (
                seen.full_compares,
                seen.edit_checks,
                seen.refills,
                seen.dropped_edits
            ),
            (2, 1, 1, 1)
        );
    }

    #[test]
    fn equal_texts_need_no_refill() {
        assert_eq!(
            verify_texts("uno\n\ndue", "uno\n\ndue"),
            Verification::Consistent
        );
    }

    #[test]
    fn a_length_mismatch_refills() {
        assert_eq!(
            verify_texts("uno", "uno!"),
            Verification::Refill(Mismatch::Length)
        );
    }

    #[test]
    fn equal_length_with_other_text_refills() {
        // U+00E9 against U+00E8: one scalar each, different text.
        assert_eq!(
            verify_texts("caff\u{e9}", "caff\u{e8}"),
            Verification::Refill(Mismatch::Text)
        );
    }

    #[test]
    fn length_is_counted_in_scalars_not_bytes() {
        // One precomposed scalar against a base and a combining mark.
        assert_eq!(
            verify_texts("\u{e9}", "e\u{301}"),
            Verification::Refill(Mismatch::Length)
        );
        assert_eq!(
            verify_texts("\u{1F331}", "\u{1F331}"),
            Verification::Consistent
        );
    }

    fn lengths(registry: Option<usize>, session: Option<usize>) -> ChapterLengths {
        ChapterLengths {
            chapter: Uuid::nil(),
            registry,
            session,
        }
    }

    #[test]
    fn touched_chapters_that_agree_are_consistent() {
        let touched = [lengths(Some(4), Some(4)), lengths(Some(0), Some(0))];
        assert_eq!(verify_touched(&touched, 9, 9), Verification::Consistent);
    }

    #[test]
    fn a_touched_chapter_with_another_length_refills() {
        let touched = [lengths(Some(4), Some(5))];
        assert_eq!(
            verify_touched(&touched, 9, 9),
            Verification::Refill(Mismatch::Length)
        );
    }

    #[test]
    fn a_chapter_one_side_does_not_know_refills() {
        assert_eq!(
            verify_touched(&[lengths(None, Some(1))], 1, 1),
            Verification::Refill(Mismatch::Length)
        );
        assert_eq!(
            verify_touched(&[lengths(Some(1), None)], 1, 1),
            Verification::Refill(Mismatch::Length)
        );
    }

    #[test]
    fn a_buffer_that_disagrees_with_the_registry_total_refills() {
        let touched = [lengths(Some(4), Some(4))];
        assert_eq!(
            verify_touched(&touched, 10, 9),
            Verification::Refill(Mismatch::Length)
        );
    }

    #[test]
    fn production_source_holds_no_opened_book_mutex_or_borrow_return() {
        let source = include_str!("book_editor.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        assert!(!production.contains("OpenedBook"));
        assert!(!production.contains("Mutex"));
        assert!(!production.contains("-> Ref<"));
        assert!(!production.contains("-> RefMut<"));
    }

    struct Harness {
        page: Page,
        heads: ChapterHeads,
        toasts: Rc<Cell<usize>>,
    }

    fn harness() -> Harness {
        let theme = PageTheme::paper();
        let view = ManuscriptView::new();
        let table = build_tag_table(&theme, TagMetrics::new(17.0, 1.0));
        view.set_buffer(Some(&gtk::TextBuffer::new(Some(&table))));
        let banner = SaveBanner::new(|_| {});
        let book_pane = BookPane::new(Callbacks {
            on_activate: Box::new(|_| {}),
            on_move: Box::new(|_, _| {}),
            on_new_chapter: Box::new(|| {}),
        });
        let margin_pane = MarginPane::new();
        let project = ProjectPage::new("Book", &book_pane, &margin_pane, &banner, &view);
        let heads = ChapterHeads::new(view.upcast_ref::<gtk::TextView>(), &theme);
        let toasts = Rc::new(Cell::new(0));
        let counter = toasts.clone();
        let page = Page {
            project,
            view,
            book_pane,
            margin_pane,
            banner,
            toast: Rc::new(move |_| counter.set(counter.get() + 1)),
        };
        Harness {
            page,
            heads,
            toasts,
        }
    }

    struct Fixture {
        _root: tempfile::TempDir,
        library: Library,
        id: Uuid,
        chapters: Vec<Uuid>,
    }

    fn three_chapter_library() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut book = library.create("Book", "it-IT").unwrap();
        let first = book.manifest.chapters[0].id;
        library
            .save_chapter(&mut book, first, "uno due tre")
            .unwrap();
        library.append_chapter(&mut book, None, "").unwrap();
        library
            .append_chapter(&mut book, None, "quattro \u{1F331}")
            .unwrap();
        Fixture {
            chapters: book.manifest.chapters.iter().map(|c| c.id).collect(),
            id: book.manifest.book.id,
            library,
            _root: root,
        }
    }

    fn buffer_text(editor: &BookEditor) -> String {
        let buffer = editor.view().buffer();
        buffer
            .slice(&buffer.start_iter(), &buffer.end_iter(), true)
            .to_string()
    }

    /// The GTK half in one test function. GTK may be initialised on one thread
    /// only, and the two GTK tests of `buffer_render` panic when this thread got
    /// there first, so it is ignored in the shared test run and runs alone:
    /// `xvfb-run -a dbus-run-session -- cargo test --locked -p stesura
    /// ui::book_editor -- --ignored`. A host without a display skips it.
    #[test]
    #[ignore = "initialises GTK on its own thread; run alone under xvfb-run with --ignored"]
    fn the_editor_opens_verifies_recovers_and_closes() {
        if adw::init().is_err() {
            eprintln!("no display: the GTK half of the book editor test is skipped");
            return;
        }

        // S1: open three chapters; session, registry and buffer agree.
        let fixture = three_chapter_library();
        let rig = harness();
        let toasts = rig.toasts.clone();
        let editor = BookEditor::open(fixture.library.clone(), fixture.id, rig.page, rig.heads)
            .expect("the book opens");
        assert_eq!(editor.id, fixture.id);
        let projection = editor.session().borrow().manuscript().project().text;
        assert_eq!(buffer_text(&editor), projection);
        assert!(editor.verify_full());
        assert_eq!(editor.stats().snapshot().full_compares, 1);
        assert_eq!(editor.stats().snapshot().refills, 0);
        assert_eq!(toasts.get(), 0);
        assert!(!editor.applying().get());

        // A buffer that drifts from the session is refilled, with a toast.
        let buffer = editor.view().buffer();
        let mut at = buffer.start_iter();
        buffer.insert(&mut at, "drift");
        assert!(!editor.verify_full());
        assert_eq!(buffer_text(&editor), projection);
        assert_eq!(editor.stats().snapshot().refills, 1);
        assert_eq!(toasts.get(), 1);
        assert!(editor.verify_full(), "the refilled buffer is consistent");

        // A clean editor closes.
        let Ok(()) = editor.close() else {
            panic!("a clean editor must close");
        };

        // A failing flush blocks the close and leaves the editor usable.
        let fixture = three_chapter_library();
        let rig = harness();
        let editor = BookEditor::open(fixture.library.clone(), fixture.id, rig.page, rig.heads)
            .expect("the book opens");
        let at = Position {
            chapter: fixture.chapters[1],
            offset: 0,
        };
        let outcome = editor
            .session()
            .borrow_mut()
            .replace(TextEdit {
                start: at,
                end: at,
                text: "nuovo",
                source: EditSource::Typing,
            })
            .expect("the edit applies");
        assert!(matches!(outcome, EditOutcome::Applied { .. }));
        // The file changes under the session: the next flush is an external change.
        let mut other = fixture.library.load(fixture.id).unwrap();
        fixture
            .library
            .save_chapter(&mut other, fixture.chapters[0], "altrove")
            .unwrap();

        let Err(blocked) = editor.close() else {
            panic!("a failing flush must block the close");
        };
        assert!(matches!(blocked.failure, StorageFailure::ExternalChange));
        let editor = blocked.editor;
        assert!(editor
            .session()
            .borrow()
            .manuscript()
            .project()
            .text
            .contains("nuovo"));
        // The closing compare found the buffer behind the session and refilled it.
        assert_eq!(editor.stats().snapshot().refills, 1);
        assert!(buffer_text(&editor).contains("nuovo"));
        assert!(editor.verify_full());
        assert_eq!(
            buffer_text(&editor),
            editor.session().borrow().manuscript().project().text
        );
    }
}
