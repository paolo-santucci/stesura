//! Export… : the file chooser, the run in the background and its result
//! (FR-30, EXP-08, bible 6.8).
//!
//! The page stays editable while a book is exported: the PDF has the text of the
//! moment the author chose the file. One export runs at a time, and the action
//! is disabled meanwhile. The progress sits above the corner status with Cancel;
//! a failure is a banner that stays until the author has read it or exports
//! again.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gio, glib};
use stesura_core::export::{CancelFlag, Destination, ExportError, Typst};
use stesura_core::page_format::PageFormat;

use super::book_editor::BookEditor;
use super::corner_status::DESK_LABEL_MARGIN;
use super::output_text;
use super::output_tools::BookSnapshot;

/// Distance of the progress from the bottom of the desk, over the corner status.
const PROGRESS_BOTTOM: i32 = 3 * DESK_LABEL_MARGIN;

/// The PDF export of one open book.
pub(super) struct PdfExport {
    editor: Weak<BookEditor>,
    window: glib::WeakRef<adw::ApplicationWindow>,
    app: adw::Application,
    typst: Typst,
    /// The size of the pages in use.
    page_format: Rc<Cell<PageFormat>>,
    /// `win.export`, disabled while an export runs.
    action: gio::SimpleAction,
    show_toast: Rc<dyn Fn(&adw::Toast)>,
    progress: gtk::Box,
    banner: adw::Banner,
    /// The words behind "Show Details".
    details: RefCell<String>,
    running: RefCell<Option<CancelFlag>>,
}

impl PdfExport {
    pub(super) fn new(
        editor: &Rc<BookEditor>,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
        typst: Typst,
        page_format: Rc<Cell<PageFormat>>,
        action: gio::SimpleAction,
        show_toast: Rc<dyn Fn(&adw::Toast)>,
    ) -> Rc<Self> {
        let (progress, cancel) = progress();
        let banner = adw::Banner::new(&gettext("The PDF was not exported"));
        banner.set_button_label(Some(&pgettext("save banner action", "Show Details")));
        let project = &editor.page().project;
        project.add_to_desk(&progress);
        project.add_banner(&banner);
        let this = Rc::new(Self {
            editor: Rc::downgrade(editor),
            window: window.downgrade(),
            app: app.clone(),
            typst,
            page_format,
            action,
            show_toast,
            progress,
            banner,
            details: RefCell::default(),
            running: RefCell::new(None),
        });
        let weak = Rc::downgrade(&this);
        cancel.connect_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.cancel();
            }
        });
        let weak = Rc::downgrade(&this);
        this.banner.connect_button_clicked(move |_| {
            if let Some(this) = weak.upgrade() {
                this.show_details();
            }
        });
        this
    }

    /// Asks where to put the PDF, then writes it there. The chooser itself asks
    /// before it hands over the name of a file that exists.
    pub(super) fn choose_file(self: &Rc<Self>) {
        let (Some(editor), Some(window)) = (self.editor.upgrade(), self.window.upgrade()) else {
            return;
        };
        if self.running.borrow().is_some() {
            return;
        }
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(&gettext("PDF documents")));
        filter.add_mime_type("application/pdf");
        let title = editor.session().borrow().manifest().book.title.clone();
        let chooser = gtk::FileDialog::builder()
            .title(gettext("Export to PDF"))
            .accept_label(gettext("Export"))
            .initial_name(output_text::file_name(&title))
            .default_filter(&filter)
            .modal(true)
            .build();
        let weak = Rc::downgrade(self);
        chooser.save(Some(&window), None::<&gio::Cancellable>, move |chosen| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            match chosen {
                Ok(file) => match file.path() {
                    Some(path) => this.write_to(path),
                    // A place that is not a folder of this computer.
                    None => this.fail(gettext("Choose a folder on this computer.")),
                },
                Err(error) if error.matches(gtk::DialogError::Dismissed) => {}
                Err(error) if error.matches(gtk::DialogError::Cancelled) => {}
                Err(_) => this.fail(gettext("The file chooser could not open.")),
            }
        });
    }

    /// Exports the book as it is now to `path`, which the author has just chosen.
    /// Does nothing while another export runs.
    pub(super) fn write_to(self: &Rc<Self>, path: PathBuf) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if self.running.borrow().is_some() {
            return;
        }
        let book = BookSnapshot::of(&editor, self.page_format.get());
        let destination = Destination::chosen(path.clone());
        let cancel = CancelFlag::default();
        self.running.replace(Some(cancel.clone()));
        self.action.set_enabled(false);
        self.banner.set_revealed(false);
        self.progress.set_visible(true);
        self.progress.announce(
            &gettext("Exporting…"),
            gtk::AccessibleAnnouncementPriority::Low,
        );

        let typst = self.typst.clone();
        let run =
            gio::spawn_blocking(move || typst.export_pdf(&book.compose(), &destination, &cancel));
        // Keeps the process until the compiler is gone and its files with it.
        let hold = self.app.hold();
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let result = run
                .await
                .unwrap_or_else(|_| Err(ExportError::Compiler(String::new())));
            drop(hold);
            if let Some(this) = weak.upgrade() {
                this.finish(result, path);
            }
        });
    }

    fn finish(&self, result: Result<usize, ExportError>, path: PathBuf) {
        self.running.replace(None);
        self.action.set_enabled(true);
        // The keyboard may be on Cancel, which is about to go.
        let had_focus = self.progress.focus_child().is_some();
        self.progress.set_visible(false);
        if let Some(editor) = self.editor.upgrade().filter(|_| had_focus) {
            editor.view().grab_focus();
        }
        match result {
            Ok(_) => (self.show_toast)(&self.exported(path)),
            Err(ExportError::Cancelled) => (self.show_toast)(&plain_toast(&gettext(
                "Export cancelled. No file was written",
            ))),
            Err(error) => self.fail(output_text::failure(&error)),
        }
    }

    /// The toast that names the new file and opens it.
    fn exported(&self, path: PathBuf) -> adw::Toast {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let toast = plain_toast(&gettext("“{file}” exported").replace("{file}", &name));
        toast.set_button_label(Some(&pgettext("export result", "Open")));
        let window = self.window.clone();
        toast.connect_button_clicked(move |_| {
            let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(&path)));
            // Without a PDF viewer the system says so itself.
            launcher.launch(window.upgrade().as_ref(), None::<&gio::Cancellable>, |_| {});
        });
        toast
    }

    fn fail(&self, details: String) {
        self.details.replace(details);
        self.banner.set_revealed(true);
        if let Some(editor) = self.editor.upgrade() {
            editor.page().project.announce(&self.banner.title());
        }
    }

    /// Says why the export failed. Once it is read, the banner goes.
    fn show_details(self: &Rc<Self>) {
        let dialog = adw::AlertDialog::new(
            Some(&self.banner.title()),
            Some(self.details.borrow().as_str()),
        );
        dialog.add_response("close", &pgettext("save banner action", "Close"));
        dialog.add_response("again", &pgettext("save banner action", "Try Again"));
        dialog.set_default_response(Some("again"));
        dialog.set_close_response("close");
        let weak = Rc::downgrade(self);
        dialog.connect_response(None, move |_, response| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            this.banner.set_revealed(false);
            if response == "again" {
                this.choose_file();
            }
        });
        dialog.present(Some(&self.banner));
    }

    /// Stops the export that runs, if any. The chosen file stays as it was.
    pub(super) fn cancel(&self) {
        if let Some(cancel) = &*self.running.borrow() {
            cancel.cancel();
        }
    }

    /// Stops the export because its book closes, and says so.
    pub(super) fn stop_for_close(&self) {
        let Some(cancel) = self.running.take() else {
            return;
        };
        cancel.cancel();
        (self.show_toast)(&plain_toast(&gettext(
            "Export stopped because the book was closed",
        )));
    }

    /// Whether an export runs, for the smoke.
    pub(super) fn is_running(&self) -> bool {
        self.running.borrow().is_some()
    }

    /// The progress and the banner, for the smoke.
    pub(super) fn parts(&self) -> (&gtk::Box, &adw::Banner) {
        (&self.progress, &self.banner)
    }
}

fn plain_toast(title: &str) -> adw::Toast {
    adw::Toast::builder().title(title).use_markup(false).build()
}

/// The hidden progress of the desk corner and its Cancel button.
fn progress() -> (gtk::Box, gtk::Button) {
    let row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .halign(gtk::Align::End)
        .valign(gtk::Align::End)
        .margin_end(DESK_LABEL_MARGIN)
        .margin_start(DESK_LABEL_MARGIN)
        .margin_bottom(PROGRESS_BOTTOM)
        .visible(false)
        .build();
    row.add_css_class("osd");
    row.add_css_class("toolbar");
    row.append(&adw::Spinner::new());
    row.append(&gtk::Label::new(Some(&gettext("Exporting…"))));
    let cancel = gtk::Button::with_label(&pgettext("export progress", "Cancel"));
    row.append(&cancel);
    (row, cancel)
}
