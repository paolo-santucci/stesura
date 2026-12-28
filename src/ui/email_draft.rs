//! Email Draft to Myself: the book as a PDF in a message to its author (EXP-07; mockup
//! 76).
//!
//! The message opens in the mail application of the author, who sends it from there:
//! Stesura has no access to the network and sends nothing. It names the moment and the
//! SHA-256 of the words, which the author can find again from the Plain Text export. That
//! shows that a text is the same; it is no legal proof of a date.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::time::{Duration, SystemTime};
use std::{fs, io};

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gio, glib};
use stesura_core::export::{fingerprint, script_fingerprint, Destination, Typst};
use stesura_core::screenplay::counts::ScriptCounts;
use stesura_core::storage::Library;

use super::book_editor::BookEditor;
use super::book_export::BookExport;
use super::corner_status::{pages_label, words_label};
use super::error_text;
use super::export_job::{Done, Job, Place, Work};
use super::export_page::{entry, kept, setting};
use super::library_folder::DEVELOPMENT;
use super::mail_portal::{compose, mailto, Message, Opened};
use super::output_text::file_name;
use super::output_tools::{Printable, Scope};

const WIDTH: i32 = 660;
/// How long an attachment stays on this computer, for the mail application to read it.
const KEPT: Duration = Duration::from_secs(24 * 60 * 60);
/// The characters of a fingerprint that stand together.
const DIGITS: usize = 4;

/// The email draft of one open book.
pub(super) struct EmailDraft {
    editor: Weak<BookEditor>,
    window: glib::WeakRef<adw::ApplicationWindow>,
    library: Library,
    typst: Typst,
    export: Rc<BookExport>,
    /// The dialog, while it is on screen.
    dialog: RefCell<Option<adw::Dialog>>,
}

/// The book of one moment, and what its message says.
#[derive(Clone)]
struct Draft {
    text: Printable,
    /// The title and the moment, such as "The Lighthouse Keeper, 27 December 2026, 19.42".
    name: String,
    /// "The whole book, 48,312 words" or "The whole screenplay, 8 pages".
    size: String,
    fingerprint: String,
}

impl Draft {
    fn of(editor: &BookEditor) -> Option<Self> {
        let text = Printable::of(editor, Scope::Book)?;
        let (size, fingerprint) = match &text {
            Printable::Book(book) => {
                let words = book.manuscript.story_words();
                let words = words_label(u64::try_from(words).unwrap_or(u64::MAX));
                let size = gettext("The whole book, {words}").replace("{words}", &words);
                (size, fingerprint(book))
            }
            Printable::Script(script) => {
                let pages = pages_label(ScriptCounts::of(&script.body, script.style).pages);
                let size = gettext("The whole screenplay, {pages}").replace("{pages}", &pages);
                (size, script_fingerprint(script))
            }
        };
        // Hours and minutes with a point: a colon is not for the name of a file.
        let moment = glib::DateTime::now_local()
            .and_then(|now| now.format("%-d %B %Y, %H.%M"))
            .map(String::from)
            .unwrap_or_default();
        Some(Self {
            name: pgettext("name of an email draft", "{title}, {moment}")
                .replace("{moment}", &moment)
                .replace("{title}", &editor.session().borrow().manifest().book.title),
            size,
            fingerprint,
            text,
        })
    }

    fn message(&self, to: &str) -> Message {
        let body = [
            self.size.clone(),
            format!(
                "{}\n{}",
                gettext("Fingerprint of the text (SHA-256)"),
                self.fingerprint
            ),
            match self.text {
                Printable::Book(_) => {
                    gettext("The fingerprint is that of the Plain Text export of this text.")
                }
                Printable::Script(_) => {
                    gettext("The fingerprint is that of the Fountain export of this text.")
                }
            },
        ];
        Message {
            to: to.to_owned(),
            subject: self.name.clone(),
            body: format!("{}\n", body.join("\n\n")),
        }
    }

    fn file_name(&self) -> String {
        file_name(&self.name, "pdf")
    }
}

impl EmailDraft {
    pub(super) fn new(
        editor: &Rc<BookEditor>,
        window: &adw::ApplicationWindow,
        library: Library,
        typst: Typst,
        export: Rc<BookExport>,
    ) -> Rc<Self> {
        Rc::new(Self {
            editor: Rc::downgrade(editor),
            window: window.downgrade(),
            library,
            typst,
            export,
            dialog: RefCell::default(),
        })
    }

    /// Shows what the message will have, and asks where it goes.
    pub(super) fn open(self: &Rc<Self>) {
        // The key also works while the dialog is there.
        if self.dialog.borrow().is_some() || self.export.is_running() {
            return;
        }
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let Some(draft) = Draft::of(&editor) else {
            return;
        };
        let to = kept(self.library.publishing()).draft_to;
        let weak = Rc::downgrade(self);
        let title = editor.session().borrow().manifest().book.title.clone();
        let dialog = build(&title, &draft, to.as_deref(), {
            let draft = draft.clone();
            move |to| {
                if let Some(this) = weak.upgrade() {
                    this.keep(to);
                    this.attach(&draft, to);
                }
            }
        });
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

    /// Takes the dialog away, because the book closes.
    pub(super) fn close(&self) {
        let dialog = self.dialog.borrow().clone();
        if let Some(dialog) = dialog {
            dialog.force_close();
        }
    }

    /// The dialog on screen, for the smoke.
    pub(super) fn dialog(&self) -> Option<adw::Dialog> {
        self.dialog.borrow().clone()
    }

    /// Remembers the address. A failure is printed: it must not stop the message.
    fn keep(&self, to: &str) {
        let written = self.library.change_publishing(|own| {
            own.draft_to = setting(to, "");
        });
        if let Err(error) = written {
            eprintln!("{}", error_text::message(&error));
        }
    }

    /// Composes the PDF for the attachment, then opens the message.
    fn attach(self: &Rc<Self>, draft: &Draft, to: &str) {
        let folder = glib::user_cache_dir().join(DEVELOPMENT).join("email-draft");
        // Without a folder the author chooses one, and attaches the file themselves.
        let folder = match fresh_folder(&folder) {
            Ok(folder) => folder,
            Err(error) => {
                eprintln!("The folder of the attachments: {}", error.kind());
                return self.save_for_message(draft, to);
            }
        };
        let path = folder.join(draft.file_name());
        let weak = Rc::downgrade(self);
        let (draft_then, to) = (draft.clone(), to.to_owned());
        let file = path.clone();
        let next = move || {
            glib::spawn_future_local(async move {
                let opened = compose(&draft_then.message(&to), &file).await;
                if let (Opened::No, Some(this)) = (opened, weak.upgrade()) {
                    this.save_for_message(&draft_then, &to);
                }
            });
        };
        let place = Place::Fixed(path);
        self.export
            .choose_place(self.job(draft, place, move |_| Done::Then(Box::new(next.clone()))));
    }

    /// Where the desktop cannot attach a file: the author puts the PDF somewhere, and the
    /// message opens without it.
    fn save_for_message(self: &Rc<Self>, draft: &Draft, to: &str) {
        let place = Place::File {
            name: draft.file_name(),
            kind: gettext("PDF"),
            media_type: "application/pdf",
            extension: "pdf",
        };
        let address = mailto(&draft.message(to));
        let weak = Rc::downgrade(self);
        let job = self.job(draft, place, move |path| {
            let (weak, address, path) = (weak.clone(), address.clone(), path.to_path_buf());
            Done::Then(Box::new(move || {
                if let Some(this) = weak.upgrade() {
                    this.explain(&address, path);
                }
            }))
        });
        self.export.choose_place(job);
    }

    /// Says that the author has to attach the file, and opens the message.
    fn explain(&self, address: &str, path: PathBuf) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let dialog = adw::AlertDialog::new(
            Some(&gettext("Attach the File Yourself")),
            Some(
                &gettext("Your mail application cannot take the file from Stesura. The message opens without it: attach “{file}” before you send it.")
                    .replace("{file}", &name),
            ),
        );
        dialog.add_response("cancel", &pgettext("button", "_Cancel"));
        dialog.add_response("open", &gettext("Open Message"));
        dialog.set_response_appearance("open", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("open"));
        dialog.set_close_response("cancel");
        let launcher = gtk::UriLauncher::new(address);
        let weak = window.downgrade();
        dialog.connect_response(Some("open"), move |_, _| {
            // Without an application for it the system says so itself.
            launcher.launch(weak.upgrade().as_ref(), None::<&gio::Cancellable>, |_| {});
        });
        dialog.present(Some(&window));
    }

    /// The PDF of `draft` as it is, whatever the author writes meanwhile: its fingerprint
    /// is in the message.
    fn job(&self, draft: &Draft, place: Place, done: impl Fn(&Path) -> Done + 'static) -> Job {
        let (text, typst) = (draft.text.clone(), self.typst.clone());
        Job {
            scope: Scope::Book,
            format: None,
            place,
            start: Box::new(move |_, path| {
                let destination = Destination::chosen(path.to_path_buf());
                let (text, typst) = (text.clone(), typst.clone());
                Ok(Work {
                    run: Box::new(move |cancel| {
                        typst
                            .export_pdf(&text.composition(), &destination, cancel)
                            .map(|_| ())
                    }),
                    done: done(path),
                })
            }),
        }
    }
}

/// The dialog for the book called `title`. `chosen` runs with the address after Open
/// Message.
fn build(
    title: &str,
    draft: &Draft,
    to: Option<&str>,
    chosen: impl Fn(&str) + 'static,
) -> adw::Dialog {
    let address = entry(&gettext("Send To"), to, "");
    address.set_input_purpose(gtk::InputPurpose::Email);
    let first = adw::PreferencesGroup::new();
    first.add(&address);
    let note = adw::PreferencesGroup::builder()
        .description(gettext(
            "Your mail application opens with the message ready. Nothing leaves until you send it there.",
        ))
        .build();
    let file = property(&draft.file_name(), &draft.size);
    let print = property(&gettext("Fingerprint of the text (SHA-256)"), "");
    // Digits and letters only, so nothing to escape.
    print.set_use_markup(true);
    let digits = format!("<tt>{}</tt>", short(&draft.fingerprint));
    print.set_subtitle(&digits);
    print
        .upcast_ref::<gtk::Widget>()
        .update_property(&[gtk::accessible::Property::Description(&draft.fingerprint)]);
    print.set_tooltip_text(Some(&draft.fingerprint));
    let inside = adw::PreferencesGroup::builder()
        .title(gettext("In the Message"))
        .build();
    inside.add(&file);
    inside.add(&print);
    let page = adw::PreferencesPage::new();
    for group in [&first, &note, &inside] {
        page.add(group);
    }

    let cancel = gtk::Button::with_mnemonic(&pgettext("button", "_Cancel"));
    let open = gtk::Button::with_label(&gettext("Open Message"));
    open.add_css_class("suggested-action");
    let own_title = gettext("Email Draft to Myself");
    let header = adw::HeaderBar::builder()
        .show_start_title_buttons(false)
        .show_end_title_buttons(false)
        .title_widget(&adw::WindowTitle::new(&own_title, title))
        .build();
    header.pack_start(&cancel);
    header.pack_end(&open);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&page));
    let dialog = adw::Dialog::builder()
        .title(&own_title)
        .content_width(WIDTH)
        .child(&view)
        .default_widget(&open)
        .focus_widget(&address)
        .build();
    dialog.set_widget_name("email-draft");

    // The author can also write the address in the message.
    let check = move |address: &adw::EntryRow| {
        let text = address.text();
        let is_right = text.trim().is_empty() || is_address(&text);
        open.set_sensitive(is_right);
        if is_right {
            address.remove_css_class("error");
        } else {
            address.add_css_class("error");
        }
    };
    let button = dialog.default_widget().and_downcast::<gtk::Button>();
    check(&address);
    address.connect_changed(check);
    let weak = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
    });
    let weak = dialog.downgrade();
    if let Some(button) = button {
        button.connect_clicked(move |_| {
            if let Some(dialog) = weak.upgrade() {
                dialog.close();
            }
            chosen(address.text().trim());
        });
    }
    dialog
}

/// A row that says something and does nothing.
fn property(title: &str, subtitle: &str) -> adw::ActionRow {
    adw::ActionRow::builder()
        .use_markup(false)
        .title(title)
        .subtitle(subtitle)
        .build()
}

/// Whether `text` looks like one address. The mail application knows better, so only a
/// slip of the hand is caught.
fn is_address(text: &str) -> bool {
    let text = text.trim();
    let (name, place) = text.rsplit_once('@').unwrap_or_default();
    !name.is_empty() && !place.is_empty() && !text.contains(char::is_whitespace)
}

/// The start and the end of a fingerprint, in groups that an eye can compare.
fn short(fingerprint: &str) -> String {
    let groups: Vec<&str> = (0..fingerprint.len())
        .step_by(DIGITS)
        .filter_map(|at| fingerprint.get(at..at + DIGITS))
        .collect();
    match groups.as_slice() {
        [a, b, c, d, .., y, z] => format!("{a} {b} {c} {d} … {y} {z}"),
        _ => fingerprint.to_owned(),
    }
}

/// A new empty folder in `folder` for one attachment. Those of the days before are taken
/// away: the message has them, or was never sent.
fn fresh_folder(folder: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let now = SystemTime::now();
    for old in fs::read_dir(folder)?.flatten() {
        let changed = old.metadata().and_then(|data| data.modified());
        let is_old = changed.is_ok_and(|then| now.duration_since(then).is_ok_and(|age| age > KEPT));
        if is_old {
            // One that stays is tried again the next time.
            let _ = fs::remove_dir_all(old.path());
        }
    }
    // Private to the author, like every temporary folder.
    Ok(tempfile::Builder::new()
        .prefix("draft-")
        .tempdir_in(folder)?
        .keep())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::FileTimes;

    #[test]
    fn a_fingerprint_shows_its_two_ends() {
        let whole = format!("9f2c41d807be5a63{}c1e47730", "0".repeat(40));
        assert_eq!(short(&whole), "9f2c 41d8 07be 5a63 … c1e4 7730");
    }

    #[test]
    fn a_slip_in_the_address_is_seen() {
        for right in ["anna@example.org", " a+b@c "] {
            assert!(is_address(right), "{right}");
        }
        for wrong in ["", "anna", "anna@", "@example.org", "a b@c"] {
            assert!(!is_address(wrong), "{wrong}");
        }
    }

    #[test]
    fn the_attachments_of_yesterday_go_away() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("email-draft");
        let old = fresh_folder(&folder).unwrap();
        fs::write(old.join("a.pdf"), "a").unwrap();
        let new = fresh_folder(&folder).unwrap();
        assert!(old.join("a.pdf").exists() && new != old);
        let before = SystemTime::now() - 2 * KEPT;
        let times = FileTimes::new().set_modified(before);
        fs::File::open(&old).unwrap().set_times(times).unwrap();
        fresh_folder(&folder).unwrap();
        assert!(!old.exists() && new.exists());
    }
}
