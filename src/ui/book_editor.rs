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

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gettextrs::gettext;
use gtk::glib;
use gtk::prelude::*;
use stesura_core::editing_session::{ChangeReport, EditingSession, StorageFailure};
use stesura_core::manuscript::{BlockKind, ChapterLayout, Note};
use stesura_core::storage::Library;
use stesura_core::Result;
use uuid::Uuid;

use super::book_pane::BookPane;
use super::book_pane::{Chapter, Snapshot};
use super::buffer_render::{self, RenderTarget};
use super::chapter_heads::{ChapterHeads, Placement};
use super::chapter_label::{heading, Heading};
use super::chapter_registry::{ChapterRegistry, ChapterTally};
use super::corner_status::{CornerText, SaveState};
use super::error_text;
use super::flush_pump::{FlushPump, FlushSnapshot};
use super::hosts::slots::MANUSCRIPT_VIEW;
use super::hosts::status_host::BookWords;
use super::hosts::BookHosts;
use super::manuscript_view::ManuscriptView;
use super::margin_pane::MarginPane;
use super::page_area::PageArea;
use super::page_glide::Travel;
use super::page_surface::PageSurface;
use super::project_window::ProjectPage;
use super::save_banner::SaveBanner;
use super::smoke::keyboard::{report, Line, Status};
use super::title_marks::TitleMarks;
use super::view_zoom::ViewZoom;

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
    pub(super) project: Rc<ProjectPage>,
    pub(super) view: ManuscriptView,
    /// What holds the view, and the pages of a module while they are shown.
    pub(super) area: PageArea,
    pub(super) book_pane: BookPane,
    pub(super) margin_pane: MarginPane,
    /// The hosts of this book window. They live and die with the page, so a
    /// registration never reaches the next book (FR-11).
    pub(super) hosts: BookHosts,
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

/// What a module says in the corners in place of the chapter and the words, for a save
/// state.
pub(super) type CornerSource = Rc<dyn Fn(SaveState) -> CornerText>;

/// Where the caret is, for the chrome.
struct CaretPlace {
    chapter: Uuid,
    /// How far into the chapter the caret is, 0 to 100.
    percent: u8,
}

/// `offset` as a whole percentage of `len`, rounded down so that 100 is only
/// the end. An empty chapter has no way to go and gives 0.
fn percent_of(offset: usize, len: usize) -> u8 {
    let percent = (offset.min(len) * 100).checked_div(len).unwrap_or(0);
    u8::try_from(percent).unwrap_or(100)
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
    zoom: ViewZoom,
    heads: RefCell<ChapterHeads>,
    pump: Rc<FlushPump<EditingSession>>,
    /// The save state the live region last announced.
    announced: Cell<SaveState>,
    /// Whether the author knows that the snapshot of the day fails: every save tries
    /// it again.
    day_failure_told: Cell<bool>,
    /// The chapter the panes show as the caret's; written by `refresh_chrome`.
    shown_chapter: Cell<Uuid>,
    /// True while an update of `follow_caret` waits for its idle.
    caret_moved: Cell<bool>,
    /// True while a `refresh_chrome` of `queue_chrome` waits for its idle.
    chrome_queued: Cell<bool>,
    /// True when the text was written while another view was on screen, so that the
    /// page must go to the caret when it comes back.
    written_behind: Cell<bool>,
    /// A chapter made while another view was on screen: its page is shown when the
    /// Manuscript comes back, if the caret is still in it.
    new_page: Cell<Option<Uuid>>,
    /// Says what the corners show, in place of the chapter and the words.
    corner: RefCell<Option<CornerSource>>,
    /// Told at the end of every `refresh_chrome`.
    chrome_listeners: RefCell<Vec<Rc<dyn Fn()>>>,
    /// Told when the caret moved inside its chapter.
    caret_listeners: RefCell<Vec<Rc<dyn Fn()>>>,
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
        let zoom = ViewZoom::new(&page.hosts.views, &page.area);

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
                zoom,
                heads: RefCell::new(heads),
                pump,
                announced: Cell::new(SaveState::Saved),
                day_failure_told: Cell::new(false),
                shown_chapter: Cell::new(Uuid::nil()),
                caret_moved: Cell::new(false),
                chrome_queued: Cell::new(false),
                written_behind: Cell::new(false),
                new_page: Cell::new(None),
                corner: RefCell::new(None),
                chrome_listeners: RefCell::new(Vec::new()),
                caret_listeners: RefCell::new(Vec::new()),
            }
        });

        // The sheets move with the width, the zoom, the scroll and every apply:
        // the view says so on an idle, and the heads follow (FR-20 to FR-22).
        let weak = Rc::downgrade(&editor);
        editor.page.view.connect_layout_changed(move || {
            if let Some(editor) = weak.upgrade() {
                editor.place_heads();
                editor.place_desk_margin();
            }
        });
        editor.fill(&layouts);
        let buffer = editor.page.view.buffer();
        buffer.place_cursor(&buffer.start_iter());
        let weak = Rc::downgrade(&editor);
        buffer.connect_cursor_position_notify(move |_| {
            if let Some(editor) = weak.upgrade() {
                editor.follow_caret();
            }
        });
        let weak = Rc::downgrade(&editor);
        let views = editor.page.hosts.views.stack();
        views.connect_visible_child_notify(move |_| {
            let Some(editor) = weak.upgrade() else {
                return;
            };
            if !editor.shows_manuscript() {
                return;
            }
            let written = editor.written_behind.take();
            let new_page = editor.new_page.take();
            let caret_chapter = editor.caret_place().map(|place| place.chapter);
            match new_page.filter(|chapter| caret_chapter == Some(*chapter)) {
                Some(chapter) => editor.show_page_of(chapter, Travel::AtOnce),
                None if written => editor.surface().reveal_caret(),
                None => {}
            }
        });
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

    /// The zoom of each view.
    pub(super) fn zoom(&self) -> &ViewZoom {
        &self.zoom
    }

    /// The widget that shows the text now.
    pub(super) fn surface(&self) -> Rc<dyn PageSurface> {
        self.page.area.surface()
    }

    /// The continuous view, which owns the tags and the widgets in the text.
    pub(super) fn view(&self) -> &ManuscriptView {
        &self.page.view
    }

    /// The window page the editor drives.
    pub(super) fn page(&self) -> &Page {
        &self.page
    }

    /// The chapter the panes show as the caret's.
    pub(super) fn shown_chapter(&self) -> Uuid {
        self.shown_chapter.get()
    }

    /// Whether the Manuscript is the view on screen: the commands on its text
    /// and its selection apply only then.
    pub(super) fn shows_manuscript(&self) -> bool {
        self.page.hosts.views.visible() == MANUSCRIPT_VIEW
    }

    /// Notes that the text on the page was written. A page that is off screen has
    /// no size to scroll in, so it goes to the caret when it comes back; a page
    /// where nothing was written keeps the author's place.
    pub(super) fn note_written(&self) {
        if !self.shows_manuscript() {
            self.written_behind.set(true);
        }
    }

    /// Shows the text of the book, with the focus in it, when another view is
    /// on screen.
    pub(super) fn show_manuscript(&self) {
        if !self.shows_manuscript() {
            self.page.hosts.views.show(MANUSCRIPT_VIEW);
        }
    }

    /// Puts the caret at the first character of `chapter` and scrolls its sheet
    /// into view, whichever view is on screen; the panes follow at once.
    pub(super) fn place_in_chapter(&self, chapter: Uuid) {
        let start = self
            .registry
            .borrow()
            .view(chapter)
            .map(|view| view.start.clone());
        let Some(start) = start else {
            return;
        };
        let buffer = self.page.view.buffer();
        buffer.place_cursor(&buffer.iter_at_mark(&start));
        self.show_page_of(chapter, Travel::AtOnce);
        self.refresh_chrome();
    }

    /// Shows the hits of a search in the titles, and takes away those before.
    pub(super) fn mark_titles(&self, marks: TitleMarks) {
        self.heads.borrow_mut().set_marks(&marks);
        self.surface().mark_titles(marks);
    }

    /// Brings the first page of `chapter` into view.
    fn show_page_of(&self, chapter: Uuid, travel: Travel) {
        let index = self
            .session
            .borrow()
            .manifest()
            .chapters
            .iter()
            .position(|candidate| candidate.id == chapter);
        if let Some(index) = index {
            self.surface().show_chapter(index, travel);
        }
    }

    /// Brings the page of `chapter`, which was just made and holds the caret, into
    /// view: at once, or when the Manuscript comes back on screen.
    pub(super) fn show_new_page(&self, chapter: Uuid) {
        self.note_written();
        if self.shows_manuscript() {
            self.show_page_of(chapter, Travel::Glide);
        } else {
            self.new_page.set(Some(chapter));
        }
    }

    /// Asks for one [`BookEditor::refresh_chrome`] on an idle, however many
    /// times it is asked before that. For edits that come one letter at a time.
    pub(super) fn queue_chrome(self: &Rc<Self>) {
        if self.chrome_queued.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let Some(editor) = weak.upgrade() {
                editor.chrome_queued.set(false);
                editor.refresh_chrome();
            }
        });
    }

    /// Calls `listener` at the end of every [`BookEditor::refresh_chrome`], which
    /// follows each change of the book and each change of the caret's chapter. It
    /// runs after a burst of typing too, so it must do little when nothing it
    /// shows changed. It holds the editor weakly.
    pub(super) fn connect_chrome_refreshed(&self, listener: impl Fn() + 'static) {
        self.chrome_listeners.borrow_mut().push(Rc::new(listener));
    }

    /// Calls `listener` on an idle after the caret moved inside its chapter; a move
    /// to another chapter refreshes the chrome. It must do little, as an arrow key
    /// that is held calls it again and again, and it holds the editor weakly.
    pub(super) fn connect_caret_moved(&self, listener: impl Fn() + 'static) {
        self.caret_listeners.borrow_mut().push(Rc::new(listener));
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
        self.note_written();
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

    /// Shows the session's text again, after a call that replaced it as a whole
    /// (a reconciliation with a file that changed outside Stesura), and
    /// redraws the chrome. A layout that cannot be read is told as a toast.
    pub(super) fn reload(&self) {
        if let Err(error) = self.refill() {
            (self.page.toast)(&error_text::message(&error));
        }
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

    /// The chapter the caret is in now. `None` in the middle of a change of the page,
    /// while the registry cannot be read or cannot place the caret.
    pub(super) fn caret_chapter(&self) -> Option<Uuid> {
        let caret = usize::try_from(self.page.view.buffer().cursor_position()).ok()?;
        let registry = self.registry.try_borrow().ok()?;
        let position = registry.tally().spans().position(caret).ok()?;
        Some(position.chapter)
    }

    /// Where the caret is, from the buffer and the registry. A caret the
    /// registry cannot place (the two disagree) is reported at the start of the
    /// first chapter, and the next `verify_full` repairs the page.
    fn caret_place(&self) -> Option<CaretPlace> {
        let caret = usize::try_from(self.page.view.buffer().cursor_position()).unwrap_or(0);
        let registry = self.registry.borrow();
        // Walk the chapters in book order to the one whose text, its end
        // included, holds the caret.
        let (chapter, text) = registry
            .tally()
            .spans()
            .chapters()
            .find(|(_, text)| caret <= text.end)
            .or_else(|| registry.tally().spans().chapters().next())?;
        Some(CaretPlace {
            chapter,
            percent: percent_of(caret.saturating_sub(text.start), text.len()),
        })
    }

    /// Asks for one update of the panes and the corner status after the caret
    /// moved (UX-17): a click, an arrow key or a jump changes no text, so no
    /// edit path refreshes them.
    ///
    /// The update runs on an idle. The buffer moves its caret in the middle of
    /// an edit, when the registry does not match the text yet, and one edit or
    /// one held arrow key moves it many times.
    fn follow_caret(self: &Rc<Self>) {
        if self.caret_moved.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            let Some(editor) = weak.upgrade() else {
                return;
            };
            editor.caret_moved.set(false);
            let chapter = editor.caret_place().map(|place| place.chapter);
            if chapter == Some(editor.shown_chapter.get()) {
                editor.refresh_status();
                // The borrow ends before a listener runs: it may reach back.
                let listeners = editor.caret_listeners.borrow().clone();
                for listener in listeners {
                    listener();
                }
            } else {
                editor.refresh_chrome();
            }
        });
    }

    /// Updates the corner status and the banner from the flush state, and
    /// announces a save error once (FR-52).
    ///
    /// This is the part of the chrome that follows every poll of the pump.
    pub(super) fn refresh_status(&self) {
        let (flush, book_title) = {
            let session = self.session.borrow();
            (
                session.flush_state().clone(),
                session.manifest().book.title.clone(),
            )
        };
        // A book has one page at least, and the caret is in one of them.
        let place = self.caret_place();
        let percent = place.as_ref().map_or(0, |place| place.percent);
        let role = {
            let session = self.session.borrow();
            let roles = session.manuscript().page_roles();
            let own = place.and_then(|place| session.manuscript().role_of(place.chapter));
            own.or(roles.first().copied())
        };
        let Some(role) = role else {
            return;
        };
        let total_words = self.registry.borrow().tally().total_words();
        let total = u64::try_from(total_words).unwrap_or(u64::MAX);
        let carried = self.session.borrow().carried_words();
        let state = SaveState::from(&flush);
        // No borrow is held here: the tool may show a toast.
        let lead = self.page.hosts.status.follow(BookWords {
            total,
            carried,
            is_saved: state == SaveState::Saved,
        });
        // The borrow ends before the module reads the book.
        let source = self.corner.borrow().clone();
        let mut text = match source {
            Some(source) => source(state),
            None => CornerText::new(role, percent, total, state),
        };
        if let Some(lead) = lead {
            text = text.led_by(&lead);
        }
        if let Some(free) = self.surface().free_desk() {
            self.page.project.set_desk_margin(free.floor() as i32);
        }
        self.page.project.set_book_title(&book_title);
        self.page.project.set_status(&text);
        self.page.banner.show_state(&flush);
        let previous = self.announced.replace(state);
        if previous != state {
            // The keyboard smoke reads the save state from this report.
            report(Line::Status(match state {
                SaveState::Saved => Status::Saved,
                SaveState::Saving => Status::Unsaved,
                SaveState::NotSaved => Status::NotSaved,
            }));
        }
        if let Some(message) = super::corner_status::announcement(previous, state) {
            self.page.project.announce(&message);
        }
    }

    /// Lets `source` say what the corners show, or the chapter and the words again.
    #[cfg_attr(
        not(feature = "screenplay"),
        allow(dead_code, reason = "only a screenplay counts something else")
    )]
    pub(super) fn set_corner(&self, source: Option<CornerSource>) {
        self.corner.replace(source);
        self.refresh_status();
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
        let roles = self.session.borrow().manuscript().page_roles();
        let headings: Vec<(Uuid, Heading)> = titles
            .iter()
            .zip(&roles)
            .map(|((id, title), role)| (*id, heading(*role, title.as_deref())))
            .collect();
        let (notes, placeholders): (Vec<String>, Vec<usize>) = {
            let session = self.session.borrow();
            let manuscript = session.manuscript();
            let note = |(id, _): &(Uuid, _)| manuscript.outline_note(*id).map(Note::text);
            let marks = |(id, _): &(Uuid, _)| manuscript.chapter_placeholders(*id).len();
            let of_chapter = |c| (note(c).unwrap_or_default(), marks(c));
            titles.iter().map(of_chapter).unzip()
        };
        let (rows, marks) = {
            let mut registry = self.registry.borrow_mut();
            let mut rows = Vec::with_capacity(titles.len());
            let mut marks = Vec::with_capacity(titles.len());
            let pages = titles.iter().zip(&roles).zip(notes).zip(placeholders);
            for ((((id, title), role), note), placeholders) in pages {
                if let Some(view) = registry.view_mut(*id) {
                    view.title.clone_from(title);
                    marks.push(view.start.clone());
                }
                rows.push(Chapter {
                    id: *id,
                    role: *role,
                    title: title.clone().unwrap_or_default(),
                    words: registry.tally().words(*id).unwrap_or(0),
                    note,
                    placeholders,
                });
            }
            (rows, marks)
        };
        let place = self.caret_place();
        let caret = place.as_ref().map_or_else(
            || titles.first().map_or(Uuid::nil(), |(id, _)| *id),
            |place| place.chapter,
        );
        let margin = rows
            .iter()
            .find(|row| row.id == caret)
            .map(|row| (row.role, row.title.clone(), row.words));

        // Borrows are gone: widgets may emit signals now.
        self.shown_chapter.set(caret);
        self.heads.borrow_mut().set_titles(&headings);
        self.page.view.set_chapter_starts(marks);
        self.page.view.set_ends_in_open_box(self.ends_in_open_box());
        self.place_heads();
        self.page.book_pane.refresh(&Snapshot {
            chapters: rows,
            caret,
        });
        if let Some((role, title, words)) = margin {
            self.page.margin_pane.refresh(role, &title, words);
        }
        self.refresh_status();
        self.surface().book_changed();
        // The borrow ends before a listener runs: it may reach back.
        let listeners = self.chrome_listeners.borrow().clone();
        for listener in listeners {
            listener();
        }
    }

    /// Whether the last line of the book is an empty line of a LitRPG box.
    fn ends_in_open_box(&self) -> bool {
        let end = self.page.view.buffer().end_iter();
        if !end.starts_line() {
            return false;
        }
        let session = self.session.borrow();
        let manuscript = session.manuscript();
        let last = manuscript.chapters().last().map(|chapter| chapter.id());
        let layout = last.and_then(|last| manuscript.chapter_layout(last).ok());
        let block = layout.and_then(|layout| layout.blocks.last().map(|block| block.kind));
        matches!(block, Some(BlockKind::BoxLine { .. }))
    }

    /// Calls `listener` with the chapter and the area, in the text view, of a
    /// chapter head that is clicked.
    pub(super) fn connect_head_clicked(
        &self,
        listener: impl Fn(Uuid, gtk::gdk::Rectangle) + 'static,
    ) {
        self.heads.borrow().connect_clicked(listener);
    }

    /// Tells that listener of a click on a heading drawn by another surface.
    pub(super) fn head_clicked(&self, chapter: Uuid, area: gtk::gdk::Rectangle) {
        // The borrow ends before the listener runs.
        let listener = self.heads.borrow().clicked();
        if let Some(listener) = listener {
            listener(chapter, area);
        }
    }

    /// Puts every chapter head over the top of its sheet.
    ///
    /// Only the sheets that touch the viewport are measured
    /// ([`ManuscriptView::sheet_rects`]); the other heads are parked, and so are
    /// all of them until the view has a width and thus a column. Runs on an
    /// idle before the frame, never inside an allocation. While the sheets cannot
    /// be measured the heads stay where they are: a layout notice follows.
    fn place_heads(&self) {
        if !self.page.view.has_measured_sheets() {
            return;
        }
        let order: Vec<Uuid> = self
            .session
            .borrow()
            .manifest()
            .chapters
            .iter()
            .map(|chapter| chapter.id)
            .collect();
        let view = &self.page.view;
        let column_x = f64::from(view.left_margin());
        let column_width =
            f64::from((view.width() - view.left_margin() - view.right_margin()).max(0));
        let placements: Vec<Placement> = view
            .sheet_rects()
            .into_iter()
            .filter(|_| column_width > 0.0)
            .filter_map(|(index, sheet)| {
                order.get(index).map(|chapter| Placement {
                    chapter: *chapter,
                    x: column_x,
                    width: column_width,
                    sheet_top: sheet.top,
                })
            })
            .collect();
        let theme = view.theme();
        let mut heads = self.heads.borrow_mut();
        heads.set_look(&theme, view.head_ink(), view.scale());
        heads.place(&placements, f64::from(theme.pad_top), theme.body_px);
    }

    /// Tells the project page how much desk is free at the right of the
    /// visible sheet, so that the right corner label can take its short form
    /// (FR-28). Nothing is told while no sheet is visible.
    fn place_desk_margin(&self) {
        let view = &self.page.view;
        // Every sheet has the same column, so the first visible one decides.
        let Some((_, sheet)) = view.sheet_rects().into_iter().next() else {
            return;
        };
        let free = f64::from(view.width()) - (sheet.x + sheet.width);
        self.page.project.set_desk_margin(free.floor() as i32);
    }

    /// The pump's callback: the flush state changed.
    fn show_flush(&self, _snapshot: &FlushSnapshot) {
        self.refresh_status();
        let failure = self.session.borrow_mut().take_day_failure();
        if let Some(error) = failure {
            if !self.day_failure_told.replace(true) {
                let about = gettext("The snapshot of the day could not be taken.");
                (self.page.toast)(&format!("{about} {}", error_text::message(&error)));
            }
        }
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
}
