//! Import Chapters…: the pages of a Word, text or Markdown file in the open book
//! (IMP-02, mockups 52 to 54).
//!
//! The command writes the book, so it is of the shell; the module More Exports has its
//! entry in the main menu and nothing else.

use std::path::PathBuf;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::{gettext, ngettext};
use gtk::glib;
use stesura_core::import::{FoundManuscript, ImportError};
use stesura_core::manuscript::{Manuscript, Position};
use stesura_core::page_kind::ChapterKind;
use uuid::Uuid;

use super::book_editor::BookEditor;
use super::manuscript_import::{choose_file, preview_dialog, read, refusal, Kinds};
use super::outline_list::number;
use super::undo_toast::UndoToast;
use super::window_actions::WindowActions;
use super::{page_place, step_render, structure_writes};

/// The command of one open book.
pub(super) struct ChapterImport {
    editor: Weak<BookEditor>,
    window: glib::WeakRef<adw::ApplicationWindow>,
    undo_toast: Rc<UndoToast>,
    /// Writes a title that is still being typed.
    commit_fields: Rc<dyn Fn()>,
    actions: WindowActions,
}

impl ChapterImport {
    /// Adds the action to `window`.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        window: &adw::ApplicationWindow,
        undo_toast: Rc<UndoToast>,
        commit_fields: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        Rc::new_cyclic(|weak: &Weak<Self>| {
            let mut actions = WindowActions::default();
            let weak = weak.clone();
            actions.add(window, "import-chapters", move || {
                if let Some(this) = weak.upgrade() {
                    this.choose();
                }
            });
            Self {
                editor: Rc::downgrade(editor),
                window: window.downgrade(),
                undo_toast,
                commit_fields,
                actions,
            }
        })
    }

    /// Takes the action away.
    pub(super) fn uninstall(&self, window: &adw::ApplicationWindow) {
        self.actions.remove_from(window);
    }

    fn choose(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let weak = Rc::downgrade(self);
        choose_file(
            &window,
            &gettext("Import Chapters"),
            Kinds::Prose,
            move |path| {
                if let Some(this) = weak.upgrade() {
                    this.look_at(path);
                }
            },
        );
    }

    /// Reads the file at `path` and shows what the book would get.
    pub(super) fn look_at(self: &Rc<Self>, path: PathBuf) {
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let (file, found) = read(path).await;
            // The book can be closed while the file is read.
            if let Some(this) = weak.upgrade() {
                this.ask(&file, found);
            }
        });
    }

    fn ask(self: &Rc<Self>, file: &str, found: Result<FoundManuscript, ImportError>) {
        let (Some(editor), Some(window)) = (self.editor.upgrade(), self.window.upgrade()) else {
            return;
        };
        (self.commit_fields)();
        let book = editor.session().borrow().manuscript().clone();
        let has_contents = book
            .chapters()
            .iter()
            .any(|page| page.kind() == ChapterKind::Contents);
        // A book has one Contents.
        let found = found.and_then(|found| {
            if has_contents {
                found.without_contents()
            } else {
                Ok(found)
            }
        });
        let found = match found {
            Ok(found) => found,
            Err(error) => {
                refusal::dialog(file, &error).present(Some(&window));
                return;
            }
        };
        let caret = page_place::caret(&editor).map(|caret| caret.chapter);
        let pages = book.chapters();
        let after = pages.iter().position(|page| Some(page.id()) == caret);
        let after = after.unwrap_or(pages.len() - 1);
        let places: Vec<_> = pages.iter().map(|page| page.id()).collect();
        let added = found.pages.clone();
        let weak = Rc::downgrade(self);
        preview_dialog::present_chapters(file, found, book, after, &window, move |after| {
            if let Some(this) = weak.upgrade() {
                this.import(&added, places[after]);
            }
        });
    }

    /// Puts `pages` after the page `after` as one step of Undo, with the caret at the
    /// start of the first.
    fn import(&self, pages: &Manuscript, after: Uuid) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        self.undo_toast.dismiss();
        let result = {
            let mut session = editor.session().borrow_mut();
            let chapters = session.manuscript().chapters();
            let at = chapters.iter().position(|page| page.id() == after);
            // Another computer can have taken the page away: the end is a place too.
            let index = at.map_or(chapters.len(), |at| at + 1);
            let arranged = session.insert_pages(pages, index);
            let first = session.manuscript().chapters().get(index);
            arranged.map(|arranged| arranged.zip(first.map(|page| page.id())))
        };
        match result {
            Ok(Some((arranged, chapter))) => {
                step_render::present_behind(&editor, &arranged.step);
                page_place::go_to(&editor, Position { chapter, offset: 0 });
                self.undo_toast.offer(&editor.view().buffer(), &told(pages));
            }
            Ok(None) => {}
            Err(error) => structure_writes::show_failure(&editor, &error),
        }
    }
}

/// What the toast says after `pages` came.
fn told(pages: &Manuscript) -> String {
    let pages = pages.chapters();
    let kinds = pages.iter().map(|page| page.kind());
    let chapters = kinds.filter(|kind| *kind == ChapterKind::Chapter).count();
    let plural = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    let (message, count) = if chapters > 0 {
        let form = plural(chapters);
        let message = ngettext(
            "{count} chapter imported",
            "{count} chapters imported",
            form,
        );
        (message, chapters)
    } else {
        let form = plural(pages.len());
        let message = ngettext("{count} page imported", "{count} pages imported", form);
        (message, pages.len())
    };
    message.replace("{count}", &number(count))
}
