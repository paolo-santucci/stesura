//! The book as pages, from the window: Preview, Export…, Export Chapter… and Email Draft
//! to Myself (FR-29, FR-30, EXP-02, EXP-07).
//!
//! They all read the text as it is in the open session, saved or not, and compose
//! it away from the main thread. Where Stesura has no Typst compiler there is no
//! preview, no PDF, no paperback and no email draft; the other formats stay.

use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::gio;
use stesura_core::export::{Composition, Publication, ScriptPublication, Typst};
use stesura_core::manuscript::Manuscript;
use stesura_core::storage::{DeviceSettings, Library};
use uuid::Uuid;

use super::accelerators::SHORTCUTS;
use super::book_editor::BookEditor;
use super::book_export::{BookExport, ExportActions};
use super::email_draft::EmailDraft;
use super::export_format::{DOCUMENTS, PDF};
use super::hosts::menu_host::table_entry;
use super::hosts::HostItem;
use super::look;
use super::output_text;
use super::paperback_page::PAPERBACK;
use super::preview_dialog::PreviewDialog;
use super::script_export;
use super::window_actions::WindowActions;

/// The height of a US Letter page for a width of 1.
const LETTER_RATIO: f64 = 11.0 / 8.5;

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
        manuscript: Manuscript::new(vec![chapters[index].as_ref().clone()])
            .ok()?
            .aligned(manuscript.alignment()),
        headings: vec![heading],
        has_title_page: false,
        ..book
    })
}

/// The text of an open book or screenplay, ready to become pages.
#[derive(Clone)]
pub(super) enum Printable {
    Book(Publication),
    Script(ScriptPublication),
}

impl Printable {
    /// What of `editor` is printed now; `None` when the book no longer holds the chapter.
    pub(super) fn of(editor: &BookEditor, scope: Scope) -> Option<Self> {
        let script = {
            let session = editor.session().borrow();
            script_export::publication(session.manuscript(), session.manifest())
        };
        if let Some(script) = script {
            return Some(Self::Script(script));
        }
        publication(editor, scope).map(Self::Book)
    }

    /// The source for the compiler. Slow for a long text: not for the main thread.
    pub(super) fn composition(&self) -> Composition {
        match self {
            Self::Book(book) => Composition::new(book),
            Self::Script(script) => Composition::of_script(script),
        }
    }

    /// The height of a page for a width of 1.
    pub(super) fn height_ratio(&self) -> f64 {
        match self {
            Self::Book(book) => book.settings.format.height_ratio(),
            Self::Script(_) => LETTER_RATIO,
        }
    }
}

/// Preview and Export… of one open book.
pub(super) struct OutputTools {
    editor: Weak<BookEditor>,
    /// `None` where there is no compiler, and then no preview.
    typst: Option<Typst>,
    app: adw::Application,
    export: Rc<BookExport>,
    /// `None` where there is no compiler: the draft carries a PDF.
    email: Option<Rc<EmailDraft>>,
    /// The preview on screen, or the last one.
    preview: std::cell::RefCell<Option<Rc<PreviewDialog>>>,
    actions: WindowActions,
}

impl OutputTools {
    /// Adds the actions to `window`, their entries to the menus and the formats of the
    /// shell to those a book is exported in.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
        (library, device): (Library, DeviceSettings),
        show_toast: Rc<dyn Fn(&adw::Toast)>,
    ) -> Rc<Self> {
        let typst = Typst::find();
        let has_pages = typst.is_some();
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
            if has_pages {
                actions.add(window, "preview", run(Self::open_preview));
            }
            let open_draft = run(|this| {
                if let Some(email) = &this.email {
                    email.open();
                }
            });
            let export = ExportActions {
                book: actions.add(
                    window,
                    "export",
                    run(|this| this.export.choose_format(Scope::Book)),
                ),
                chapter: actions.add(window, "export-chapter", run(Self::export_chapter)),
                email: has_pages.then(|| actions.add(window, "email-draft", open_draft)),
            };
            let places = (library.clone(), device);
            let export = BookExport::new(
                editor,
                window,
                app,
                typst.clone(),
                places,
                export,
                show_toast,
            );
            let email = typst.clone().map(|typst| {
                EmailDraft::new(editor, window, library.clone(), typst, Rc::clone(&export))
            });
            Self {
                editor: Rc::downgrade(editor),
                typst,
                app: app.clone(),
                export,
                email,
                preview: std::cell::RefCell::new(None),
                actions,
            }
        });
        // After Snapshots…, which the group opens with (mockup 12).
        let entries = [
            (1, "win.preview", has_pages),
            (2, "win.export", true),
            (3, "win.email-draft", has_pages),
        ];
        for (order, action, _) in entries.into_iter().filter(|(.., is_there)| *is_there) {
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
        let formats = has_pages.then_some(PDF).into_iter().chain(DOCUMENTS);
        for format in formats {
            editor
                .page()
                .hosts
                .register("export", HostItem::Format(format))
                .expect("the formats of the shell are registered once per book");
        }
        if has_pages {
            editor
                .page()
                .hosts
                .register("export-page", HostItem::ExportPage(PAPERBACK))
                .expect("the pages of the shell are registered once per book");
        }
        this
    }

    /// Takes the actions away, stops an export that is running and closes the
    /// preview.
    pub(super) fn uninstall(&self, window: &adw::ApplicationWindow) {
        self.actions.remove_from(window);
        self.export.stop_for_close();
        if let Some(email) = &self.email {
            email.close();
        }
        if let Some(preview) = self.preview.take() {
            preview.close();
        }
    }

    /// The export, for the smoke.
    pub(super) fn export(&self) -> &Rc<BookExport> {
        &self.export
    }

    /// The email draft, for the smoke.
    pub(super) fn email(&self) -> Option<&Rc<EmailDraft>> {
        self.email.as_ref()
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
            self.export.choose_format(Scope::Chapter(chapter));
        }
    }

    fn open_preview(self: &Rc<Self>) {
        let (Some(editor), Some(typst)) = (self.editor.upgrade(), self.typst.clone()) else {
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
        let Some(book) = Printable::of(&editor, Scope::Book) else {
            return;
        };
        let parent = editor.page().project.widget().clone();
        let weak = Rc::downgrade(self);
        let preview = PreviewDialog::new(
            book,
            typst,
            self.app.upcast_ref::<gio::Application>(),
            move || {
                // What is on screen is the PDF, so there is no format to choose.
                if let Some(this) = weak.upgrade() {
                    this.export.choose_file(Scope::Book, PDF);
                }
            },
        );
        preview.present(&parent);
        self.preview.replace(Some(preview));
    }
}
