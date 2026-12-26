//! The book as pages, from the window: Preview and Export… (FR-29, FR-30).
//!
//! Both read the text as it is in the open session, saved or not, and compose
//! it away from the main thread. Where Stesura has no Typst compiler neither the
//! actions nor the menu entries exist.

use std::cell::Cell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::gio;
use stesura_core::export::{Composition, Typst};
use stesura_core::manuscript::Manuscript;
use stesura_core::page_format::PageFormat;

use super::accelerators::SHORTCUTS;
use super::book_editor::BookEditor;
use super::hosts::menu_host::table_entry;
use super::hosts::HostItem;
use super::output_text;
use super::pdf_export::PdfExport;
use super::preview_dialog::PreviewDialog;
use super::window_actions::WindowActions;

/// The book as it was when the author asked for its pages.
pub(super) struct BookSnapshot {
    manuscript: Manuscript,
    pub(super) title: String,
    language: String,
    pub(super) format: PageFormat,
    titles: Vec<Option<String>>,
}

impl BookSnapshot {
    pub(super) fn of(editor: &BookEditor, format: PageFormat) -> Self {
        let session = editor.session().borrow();
        let manifest = session.manifest();
        Self {
            manuscript: session.manuscript().clone(),
            title: manifest.book.title.clone(),
            language: manifest.book.language.clone(),
            format,
            titles: manifest
                .chapters
                .iter()
                .map(|chapter| chapter.title.clone())
                .collect(),
        }
    }

    /// The pages of the book, still to be laid out. Slow for a long book.
    pub(super) fn compose(&self) -> Composition {
        Composition::new(
            &self.manuscript,
            &self.title,
            &self.language,
            self.format,
            &output_text::headings(&self.titles),
        )
    }
}

/// Preview and Export… of one open book.
pub(super) struct OutputTools {
    editor: Weak<BookEditor>,
    typst: Typst,
    app: adw::Application,
    page_format: Rc<Cell<PageFormat>>,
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
        page_format: Rc<Cell<PageFormat>>,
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
            let export = actions.add(window, "export", run(|this| this.export.choose_file()));
            Self {
                editor: Rc::downgrade(editor),
                typst: typst.clone(),
                app: app.clone(),
                export: PdfExport::new(
                    editor,
                    window,
                    app,
                    typst,
                    Rc::clone(&page_format),
                    export,
                    show_toast,
                ),
                page_format: Rc::clone(&page_format),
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
        let parent = editor.page().project.widget().clone();
        let weak = Rc::downgrade(self);
        let preview = PreviewDialog::new(
            BookSnapshot::of(&editor, self.page_format.get()),
            self.typst.clone(),
            self.app.upcast_ref::<gio::Application>(),
            move || {
                if let Some(this) = weak.upgrade() {
                    this.export.choose_file();
                }
            },
        );
        preview.present(&parent);
        self.preview.replace(Some(preview));
    }
}
