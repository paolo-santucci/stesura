//! Export… and Export Chapter…: the choice of the format, the file chooser, the run in
//! the background and its result (FR-30, EXP-01, EXP-02, EXP-08, bible 6.8).
//!
//! Every export is a [`Job`]: one of a format is made here, the others come from the
//! pages of the dialog and from the email draft.
//!
//! The page stays editable while a book is exported: the file has the text of the
//! moment the author chose the file. One export runs at a time, and the action
//! is disabled meanwhile. The progress sits above the corner status with Cancel;
//! a failure is a banner that stays until the author has read it or exports
//! again.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gdk, gio, glib};
use stesura_core::export::{CancelFlag, Destination, DocumentFormat, ExportError, Typst};
use stesura_core::page_kind::ChapterKind;
use stesura_core::storage::{DeviceSettings, LastExport, Library};

use super::book_editor::BookEditor;
use super::corner_status::DESK_LABEL_MARGIN;
use super::cover::{Cover, CoverText};
use super::export_dialog::{Choice, Offers};
use super::export_format::{ExportFormat, FormatItem};
use super::export_job::{Done, Job, Place, Run, Work};
use super::export_page::PageContext;
use super::output_tools::{Printable, Scope};
use super::{chapter_label, error_text, export_dialog, output_text, script_export};

/// Distance of the progress from the bottom of the desk, over the corner status.
const PROGRESS_BOTTOM: i32 = 3 * DESK_LABEL_MARGIN;

/// The cover in an EPUB, 2:3 as on the shelf and large enough for the stores.
const COVER_WIDTH: i32 = 1600;
const COVER_HEIGHT: i32 = 2400;

/// The window actions that start an export. All are disabled while one runs.
pub(super) struct ExportActions {
    /// `win.export`.
    pub(super) book: gio::SimpleAction,
    /// `win.export-chapter`, enabled on a page of the story with text.
    pub(super) chapter: gio::SimpleAction,
    /// `win.email-draft`, where there is a compiler.
    pub(super) email: Option<gio::SimpleAction>,
}

/// The export of one open book.
pub(super) struct BookExport {
    editor: Weak<BookEditor>,
    window: glib::WeakRef<adw::ApplicationWindow>,
    app: adw::Application,
    /// `None` where there is no compiler, and then no PDF is offered.
    typst: Option<Typst>,
    /// Where the pages for agents and printers keep what they ask.
    library: Library,
    /// Where the format and the folder of the last export are kept.
    device: DeviceSettings,
    actions: ExportActions,
    show_toast: Rc<dyn Fn(&adw::Toast)>,
    progress: gtk::Box,
    banner: adw::Banner,
    /// The words behind "Show Details".
    details: RefCell<String>,
    /// What "Try Again" exports.
    last: RefCell<Option<Rc<Job>>>,
    running: RefCell<Option<CancelFlag>>,
    /// The choice of the format, while it is on screen.
    dialog: RefCell<Option<adw::Dialog>>,
}

impl BookExport {
    pub(super) fn new(
        editor: &Rc<BookEditor>,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
        typst: Option<Typst>,
        (library, device): (Library, DeviceSettings),
        actions: ExportActions,
        show_toast: Rc<dyn Fn(&adw::Toast)>,
    ) -> Rc<Self> {
        let (progress, cancel) = progress();
        let banner = adw::Banner::new("");
        banner.set_button_label(Some(&pgettext("save banner action", "Show Details")));
        let project = &editor.page().project;
        project.add_to_desk(&progress);
        project.add_banner(&banner);
        let this = Rc::new(Self {
            editor: Rc::downgrade(editor),
            window: window.downgrade(),
            app: app.clone(),
            typst,
            library,
            device,
            actions,
            show_toast,
            progress,
            banner,
            details: RefCell::default(),
            last: RefCell::new(None),
            running: RefCell::new(None),
            dialog: RefCell::new(None),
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
        editor
            .view()
            .buffer()
            .connect_notify_local(Some("cursor-position"), {
                let weak = Rc::downgrade(&this);
                move |_, _| {
                    if let Some(this) = weak.upgrade() {
                        this.refresh_actions();
                    }
                }
            });
        // The first words of an empty chapter, or another kind of page.
        editor.connect_chrome_refreshed({
            let weak = Rc::downgrade(&this);
            move || {
                if let Some(this) = weak.upgrade() {
                    this.refresh_actions();
                }
            }
        });
        this.refresh_actions();
        this
    }

    /// Sets which exports the author can start now.
    fn refresh_actions(&self) {
        let is_idle = self.running.borrow().is_none();
        self.actions.book.set_enabled(is_idle);
        if let Some(email) = &self.actions.email {
            email.set_enabled(is_idle);
        }
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(chapter) = editor.caret_chapter() else {
            return;
        };
        // A signal in the middle of a session call: another one follows it.
        let Ok(session) = editor.session().try_borrow() else {
            return;
        };
        let manuscript = session.manuscript();
        let mut chapters = manuscript.chapters().iter();
        let is_story = chapters.any(|own| {
            let kind = own.kind();
            own.id() == chapter && kind.tells_story() && kind != ChapterKind::Screenplay
        });
        let has_text = manuscript.chapter_len(chapter).is_ok_and(|len| len > 0);
        self.actions
            .chapter
            .set_enabled(is_idle && is_story && has_text);
    }

    /// The name suggested for the file of `scope`.
    fn suggested_name(editor: &BookEditor, scope: Scope, extension: &str) -> String {
        let session = editor.session().borrow();
        let manifest = session.manifest();
        let book = &manifest.book.title;
        let Scope::Chapter(id) = scope else {
            return output_text::file_name(book, extension);
        };
        let chapter = manifest.chapters.iter().find(|chapter| chapter.id == id);
        let role = session.manuscript().role_of(id);
        let title = role.zip(chapter).map(|(role, chapter)| {
            output_text::chapter_file_title(book, role, chapter.title.as_deref())
        });
        output_text::file_name(title.as_ref().unwrap_or(book), extension)
    }

    /// Asks for the format of `scope`, and goes on to the file. The format of the last
    /// export is chosen at first.
    pub(super) fn choose_format(self: &Rc<Self>, scope: Scope) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        // The key also works while the dialog is there.
        if self.dialog.borrow().is_some() || self.running.borrow().is_some() {
            return;
        }
        let Some(subject) = Self::subject(&editor, scope) else {
            return;
        };
        let last = self.remembered();
        let hosts = &editor.page().hosts;
        let is_script = is_script(&editor);
        let formats = if is_script {
            script_export::formats(self.typst.is_some())
        } else {
            hosts.formats.items()
        };
        // An agent and a printer get the whole book, and it is a book of prose.
        let pages = match scope {
            Scope::Book if !is_script => hosts.export_pages.items(),
            Scope::Book | Scope::Chapter(_) => Vec::new(),
        };
        let offers = Offers {
            formats: &formats,
            last: last.format.as_deref(),
            pages: &pages,
        };
        let context = self.page_context(&editor);
        let weak = Rc::downgrade(self);
        let title = action_title(scope, is_script);
        let dialog = export_dialog::build(&title, &subject, &offers, context, move |choice| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            match choice {
                Choice::Format(format) => this.choose_file(scope, format),
                Choice::Job(job) => this.choose_place(job),
            }
        });
        if let Some(dialog) = dialog {
            // Emitted as soon as it closes, while it still fades away.
            let weak = Rc::downgrade(self);
            dialog.connect_closed(move |_| {
                if let Some(this) = weak.upgrade() {
                    this.dialog.take();
                }
            });
            self.dialog.replace(Some(dialog.clone()));
            dialog.present(Some(editor.page().project.widget()));
        }
    }

    /// What the pages of the dialog are built from.
    pub(super) fn page_context(&self, editor: &Rc<BookEditor>) -> PageContext {
        PageContext {
            editor: Rc::clone(editor),
            library: self.library.clone(),
            typst: self.typst.clone(),
        }
    }

    /// What the dialog says it exports; `None` for a chapter that is gone.
    fn subject(editor: &BookEditor, scope: Scope) -> Option<String> {
        let session = editor.session().borrow();
        let manifest = session.manifest();
        let Scope::Chapter(id) = scope else {
            return Some(manifest.book.title.clone());
        };
        let chapter = manifest.chapters.iter().find(|chapter| chapter.id == id)?;
        let role = session.manuscript().role_of(id)?;
        Some(chapter_label::subject(role, chapter.title.as_deref()))
    }

    /// The last export of this device. A file that cannot be read must not stop the
    /// author: the error is printed.
    fn remembered(&self) -> LastExport {
        self.device.last_export().unwrap_or_else(|error| {
            eprintln!("{}", error_text::message(&error));
            LastExport::default()
        })
    }

    /// Asks where to put the file of `scope`, then writes it there.
    pub(super) fn choose_file(self: &Rc<Self>, scope: Scope, format: FormatItem) {
        if let Some(editor) = self.editor.upgrade() {
            self.choose_place(self.format_job(&editor, scope, format));
        }
    }

    /// The export of `scope` in one format.
    fn format_job(&self, editor: &BookEditor, scope: Scope, format: FormatItem) -> Job {
        let kind = format.format;
        let typst = self.typst.clone();
        Job {
            scope,
            format: Some(format.id),
            place: Place::File {
                name: Self::suggested_name(editor, scope, kind.extension()),
                kind: (format.title)(),
                media_type: kind.media_type(),
                extension: kind.extension(),
            },
            start: Box::new(move |editor, path| {
                let text = Printable::of(editor, scope)
                    .ok_or_else(|| gettext("This chapter is no longer in the book."))?;
                let cover = Self::cover(editor, scope, kind);
                let destination = Destination::chosen(path.to_path_buf());
                let typst = typst.clone();
                let run: Run = Box::new(move |cancel| match (kind, typst, &text) {
                    (ExportFormat::Pdf, Some(typst), _) => typst
                        .export_pdf(&text.composition(), &destination, cancel)
                        .map(|_| ()),
                    (ExportFormat::Document(document), _, Printable::Book(book)) => {
                        let cover = cover.map(|cover| cover.save_to_png_bytes());
                        document
                            .export(book, cover.as_deref(), &destination, cancel)
                            .map(|_| ())
                    }
                    (ExportFormat::Script(own), _, Printable::Script(script)) => {
                        own.export(script, &destination, cancel).map(|_| ())
                    }
                    // The PDF is only offered where there is a compiler, and a format
                    // only for the kind of text that it is for.
                    (ExportFormat::Pdf, None, _)
                    | (ExportFormat::Document(_) | ExportFormat::Script(_), ..) => {
                        Err(ExportError::Start(std::io::ErrorKind::NotFound.into()))
                    }
                });
                Ok(Work {
                    run,
                    done: Done::OpenFile(path.to_path_buf()),
                })
            }),
        }
    }

    /// Asks where the files of `job` go, then writes them there. The chooser itself
    /// asks before it hands over the name of a file that exists.
    pub(super) fn choose_place(self: &Rc<Self>, job: impl Into<Rc<Job>>) {
        let job: Rc<Job> = job.into();
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if self.running.borrow().is_some() {
            return;
        }
        let is_script = self.editor.upgrade().is_some_and(|own| is_script(&own));
        let chooser = gtk::FileDialog::builder()
            .title(action_title(job.scope, is_script))
            .accept_label(gettext("Export"))
            .modal(true)
            .build();
        // A folder that is gone leaves the choice to the desktop.
        if let Some(folder) = self.remembered().folder.filter(|folder| folder.is_dir()) {
            chooser.set_initial_folder(Some(&gio::File::for_path(folder)));
        }
        let weak = Rc::downgrade(self);
        let own = Rc::clone(&job);
        let chosen = move |chosen: Result<gio::File, glib::Error>| {
            let Some(this) = weak.upgrade() else {
                return;
            };
            match chosen.map(|file| file.path()) {
                Ok(Some(path)) => this.write(own, path),
                // A place that is not a folder of this computer.
                Ok(None) => this.fail(own, gettext("Choose a folder on this computer.")),
                Err(error) if error.matches(gtk::DialogError::Dismissed) => {}
                Err(error) if error.matches(gtk::DialogError::Cancelled) => {}
                Err(_) => this.fail(own, gettext("The file chooser could not open.")),
            }
        };
        match &job.place {
            Place::File {
                name,
                kind,
                media_type,
                extension,
            } => {
                let filter = gtk::FileFilter::new();
                filter.set_name(Some(kind));
                filter.add_mime_type(media_type);
                filter.add_suffix(extension);
                chooser.set_initial_name(Some(name));
                chooser.set_default_filter(Some(&filter));
                chooser.save(Some(&window), None::<&gio::Cancellable>, chosen);
            }
            Place::Folder => {
                chooser.select_folder(Some(&window), None::<&gio::Cancellable>, chosen);
            }
            Place::Fixed(path) => self.write(Rc::clone(&job), path.clone()),
        }
    }

    /// Exports `scope` as it is now to `path`, for the smoke, which has no file chooser.
    pub(super) fn write_to(self: &Rc<Self>, scope: Scope, format: FormatItem, path: PathBuf) {
        if let Some(editor) = self.editor.upgrade() {
            self.write(self.format_job(&editor, scope, format), path);
        }
    }

    /// Runs `job` for `path`, which the author has just chosen, with the text of now,
    /// and keeps the format and the folder for the next time. Does nothing while another
    /// export runs.
    pub(super) fn write(self: &Rc<Self>, job: impl Into<Rc<Job>>, path: PathBuf) {
        let job: Rc<Job> = job.into();
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        if self.running.borrow().is_some() {
            return;
        }
        let work = match (job.start)(&editor, &path) {
            Ok(work) => work,
            Err(reason) => return self.fail(job, reason),
        };
        self.remember(&job, &path);
        let cancel = CancelFlag::default();
        self.running.replace(Some(cancel.clone()));
        self.refresh_actions();
        self.banner.set_revealed(false);
        self.progress.set_visible(true);
        self.progress.announce(
            &gettext("Exporting…"),
            gtk::AccessibleAnnouncementPriority::Low,
        );

        let Work { run, done } = work;
        let run = gio::spawn_blocking(move || run(&cancel));
        // Keeps the process until the file is written, or the compiler is gone and its files with it.
        let hold = self.app.hold();
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let result = run
                .await
                .unwrap_or_else(|_| Err(ExportError::Compiler(String::new())));
            drop(hold);
            if let Some(this) = weak.upgrade() {
                this.finish(job, result, done);
            }
        });
    }

    /// The cover of the shelf, for the one format that has it; a chapter has none.
    fn cover(
        editor: &BookEditor,
        scope: Scope,
        format: ExportFormat,
    ) -> Option<gdk::MemoryTexture> {
        let has_cover =
            scope == Scope::Book && format == ExportFormat::Document(DocumentFormat::Epub);
        if !has_cover {
            return None;
        }
        let renderer = editor.view().native()?.renderer()?;
        let text = CoverText::of_book(editor.session().borrow().manifest());
        Cover::new(text).picture(&renderer, COVER_WIDTH, COVER_HEIGHT)
    }

    /// Keeps the format and the folder for the next export. A failure is printed: the
    /// next export proposes what this one did, and the file is written anyway.
    fn remember(&self, job: &Job, path: &Path) {
        let folder = match job.place {
            Place::File { .. } => path.parent().map(Path::to_path_buf),
            Place::Folder => Some(path.to_path_buf()),
            // Not a place of the author's.
            Place::Fixed(_) => return,
        };
        let format = job.format.map(str::to_owned);
        let kept = self.device.keep_last_export(&LastExport {
            format: format.or_else(|| self.remembered().format),
            folder,
        });
        if let Err(error) = kept {
            eprintln!("{}", error_text::message(&error));
        }
    }

    fn finish(&self, job: Rc<Job>, result: Result<(), ExportError>, done: Done) {
        self.running.replace(None);
        self.refresh_actions();
        // The keyboard may be on Cancel, which is about to go.
        let had_focus = self.progress.focus_child().is_some();
        self.progress.set_visible(false);
        if let Some(editor) = self.editor.upgrade().filter(|_| had_focus) {
            editor.view().grab_focus();
        }
        match result {
            Ok(()) => match done {
                Done::OpenFile(path) => (self.show_toast)(&self.exported(path)),
                Done::OpenFolder { message, file } => {
                    (self.show_toast)(&self.exported_to_folder(&message, file));
                }
                Done::Then(next) => next(),
            },
            Err(ExportError::Cancelled) => (self.show_toast)(&plain_toast(&gettext(
                "Export cancelled. No file was written",
            ))),
            Err(error) => self.fail(job, output_text::failure(&error)),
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
            // Without an application for it the system says so itself.
            launcher.launch(window.upgrade().as_ref(), None::<&gio::Cancellable>, |_| {});
        });
        toast
    }

    /// The toast for more files than one, which shows them in their folder.
    fn exported_to_folder(&self, message: &str, file: PathBuf) -> adw::Toast {
        let toast = plain_toast(message);
        toast.set_button_label(Some(&pgettext("export result", "Show in Folder")));
        let window = self.window.clone();
        toast.connect_button_clicked(move |_| {
            let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(&file)));
            let window = window.upgrade();
            launcher.open_containing_folder(window.as_ref(), None::<&gio::Cancellable>, |_| {});
        });
        toast
    }

    /// Shows that `job` has no file, and keeps why and what to try again.
    fn fail(&self, job: Rc<Job>, details: String) {
        self.details.replace(details);
        self.banner.set_title(&match job.scope {
            Scope::Book => gettext("The book was not exported"),
            Scope::Chapter(_) => gettext("The chapter was not exported"),
        });
        self.last.replace(Some(job));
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
            let last = this.last.borrow().clone();
            if let Some(job) = last.filter(|_| response == "again") {
                this.choose_place(job);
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

    /// Stops the export because its book closes, and says so. The choice of the format
    /// goes too.
    pub(super) fn stop_for_close(&self) {
        let dialog = self.dialog.borrow().clone();
        if let Some(dialog) = dialog {
            dialog.force_close();
        }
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

    /// The choice of the format on screen, for the smoke.
    pub(super) fn dialog(&self) -> Option<adw::Dialog> {
        self.dialog.borrow().clone()
    }

    /// The progress and the banner, for the smoke.
    pub(super) fn parts(&self) -> (&gtk::Box, &adw::Banner) {
        (&self.progress, &self.banner)
    }
}

fn is_script(editor: &BookEditor) -> bool {
    editor.session().borrow().manuscript().is_screenplay()
}

/// The title of the dialog and of the file chooser.
fn action_title(scope: Scope, is_script: bool) -> String {
    match scope {
        Scope::Book if is_script => gettext("Export Screenplay"),
        Scope::Book => gettext("Export Book"),
        Scope::Chapter(_) => gettext("Export Chapter"),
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
