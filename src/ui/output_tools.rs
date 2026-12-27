//! The book as pages, from the window: Preview, Export… and Export Chapter…
//! (FR-29, FR-30, EXP-02).
//!
//! They all read the text as it is in the open session, saved or not, and compose
//! it away from the main thread. Where Stesura has no Typst compiler neither the
//! actions nor the menu entries exist.

use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::gio;
use stesura_core::export::{Publication, Typst};
use stesura_core::manuscript::Manuscript;
use uuid::Uuid;

use super::accelerators::SHORTCUTS;
use super::book_editor::BookEditor;
use super::hosts::menu_host::table_entry;
use super::hosts::HostItem;
use super::look;
use super::output_text;
use super::pdf_export::{ExportActions, PdfExport};
use super::preview_dialog::PreviewDialog;
use super::window_actions::WindowActions;

/// What the author exports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    Book,
    /// One page, which keeps the number it has in the book (EXP-02).
    Chapter(Uuid),
}

/// The text of `editor` as it is now, with the page the author has in use, or `None`
/// when the book no longer holds the chapter.
pub(super) fn publication(editor: &BookEditor, scope: Scope) -> Option<Publication> {
    let session = editor.session().borrow();
    let manifest = session.manifest();
    let titles: Vec<Option<String>> = manifest
        .chapters
        .iter()
        .map(|chapter| chapter.title.clone())
        .collect();
    let manuscript = session.manuscript();
    let mut headings = output_text::headings(&manuscript.page_roles(), &titles);
    let book = Publication {
        id: manifest.book.id,
        title: manifest.book.title.clone(),
        author: manifest.book.author.clone(),
        language: manifest.book.language.clone(),
        manuscript: manuscript.clone(),
        headings: Vec::new(),
        settings: look::current().library,
        has_title_page: true,
    };
    let Scope::Chapter(id) = scope else {
        return Some(Publication { headings, ..book });
    };
    let chapters = manuscript.chapters();
    let index = chapters.iter().position(|chapter| chapter.id() == id)?;
    let heading = headings.swap_remove(index);
    Some(Publication {
        id,
        title: heading.bookmark.clone().unwrap_or(book.title),
        manuscript: Manuscript::new(vec![chapters[index].as_ref().clone()]).ok()?,
        headings: vec![heading],
        has_title_page: false,
        ..book
    })
}

/// Preview and Export… of one open book.
pub(super) struct OutputTools {
    editor: Weak<BookEditor>,
    typst: Typst,
    app: adw::Application,
    export: Rc<PdfExport>,
    /// The preview on screen, or the last one.
    preview: std::cell::RefCell<Option<Rc<PreviewDialog>>>,
    actions: WindowActions,
}

impl OutputTools {
    /// Adds the actions to `window` and their entries to the main menu, or
    /// nothing where there is no compiler.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
        show_toast: Rc<dyn Fn(&adw::Toast)>,
    ) -> Option<Rc<Self>> {
        let typst = Typst::find()?;
        let this = Rc::new_cyclic(|weak: &Weak<Self>| {
            let mut actions = WindowActions::default();
            let run = |handler: fn(&Rc<Self>)| {
                let weak = weak.clone();
                move || {
                    if let Some(this) = weak.upgrade() {
                        handler(&this);
                    }
                }
            };
            actions.add(window, "preview", run(Self::open_preview));
            let export = ExportActions {
                book: actions.add(
                    window,
                    "export",
                    run(|this| this.export.choose_file(Scope::Book)),
                ),
                chapter: actions.add(window, "export-chapter", run(Self::export_chapter)),
            };
            Self {
                editor: Rc::downgrade(editor),
                typst: typst.clone(),
                app: app.clone(),
                export: PdfExport::new(editor, window, app, typst, export, show_toast),
                preview: std::cell::RefCell::new(None),
                actions,
            }
        });
        // After Snapshots…, which the group opens with (mockup 12).
        for (order, action) in (1..).zip(["win.preview", "win.export"]) {
            let entry = table_entry(SHORTCUTS, action, order, false);
            editor
                .page()
                .hosts
                .register("main-menu.output", HostItem::Menu(entry))
                .expect("the output entries are registered once per book");
        }
        let entry = table_entry(SHORTCUTS, "win.export-chapter", 0, true);
        editor
            .page()
            .hosts
            .register("row-menu.export", HostItem::Menu(entry))
            .expect("the output entries are registered once per book");
        Some(this)
    }

    /// Takes the actions away, stops an export that is running and closes the
    /// preview.
    pub(super) fn uninstall(&self, window: &adw::ApplicationWindow) {
        self.actions.remove_from(window);
        self.export.stop_for_close();
        if let Some(preview) = self.preview.take() {
            preview.close();
        }
    }

    /// The export, for the smoke.
    pub(super) fn export(&self) -> &Rc<PdfExport> {
        &self.export
    }

    /// The preview that is on screen, for the smoke.
    pub(super) fn preview(&self) -> Option<Rc<PreviewDialog>> {
        self.preview.borrow().clone()
    }

    /// Exports the chapter of the caret, which the row menu has just moved there.
    fn export_chapter(self: &Rc<Self>) {
        let caret = self
            .editor
            .upgrade()
            .and_then(|editor| editor.caret_chapter());
        if let Some(chapter) = caret {
            self.export.choose_file(Scope::Chapter(chapter));
        }
    }

    fn open_preview(self: &Rc<Self>) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let on_screen = self
            .preview
            .borrow()
            .as_ref()
            .is_some_and(|preview| preview.is_open());
        // The key also works while the dialog is there.
        if on_screen {
            return;
        }
        let Some(book) = publication(&editor, Scope::Book) else {
            return;
        };
        let parent = editor.page().project.widget().clone();
        let weak = Rc::downgrade(self);
        let preview = PreviewDialog::new(
            book,
            self.typst.clone(),
            self.app.upcast_ref::<gio::Application>(),
            move || {
                if let Some(this) = weak.upgrade() {
                    this.export.choose_file(Scope::Book);
                }
            },
        );
        preview.present(&parent);
        self.preview.replace(Some(preview));
    }
}
