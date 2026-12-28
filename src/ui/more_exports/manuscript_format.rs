//! The page "Manuscript Format" of the export dialog (EXP-03, EXP-04; mockup 74).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, ngettext};
use stesura_core::export::{
    rounded_words, Destination, DocumentFormat, ManuscriptFont, ManuscriptFormat, Typst,
};
use stesura_core::storage::Library;
use uuid::Uuid;

use super::OWNER;
use crate::ui::book_editor::BookEditor;
use crate::ui::choice_row::choice_row;
use crate::ui::corner_status::grouped;
use crate::ui::error_text;
use crate::ui::export_job::{Done, Job, Place, Run, Work};
use crate::ui::export_page::{
    entry, file_title, kept, setting, BuiltPage, ExportPage, PageContext,
};
use crate::ui::output_text::file_name;
use crate::ui::output_tools::{publication, Scope};

pub(super) const MANUSCRIPT_FORMAT: ExportPage = ExportPage {
    id: "manuscript-format",
    owner: OWNER,
    order: 100,
    title: || gettext("Manuscript Format"),
    subtitle: || gettext("The layout that agents and editors ask for"),
    build,
};

/// The kind of file. A build without a compiler has only the first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Pdf,
}

impl Kind {
    /// Its id in the settings, which is also the ending of the file.
    fn id(self) -> &'static str {
        match self {
            Self::Word => "docx",
            Self::Pdf => "pdf",
        }
    }

    fn name(self) -> String {
        match self {
            Self::Word => gettext("Word Document"),
            Self::Pdf => gettext("PDF"),
        }
    }

    fn media_type(self) -> &'static str {
        match self {
            Self::Word => DocumentFormat::Docx.media_type(),
            Self::Pdf => "application/pdf",
        }
    }
}

/// What the author set.
#[derive(Clone)]
struct Choices {
    name: String,
    address: String,
    phone: String,
    email: String,
    byline: String,
    header_name: String,
    kind: Kind,
    font: ManuscriptFont,
    writes_end: bool,
}

fn build(context: &PageContext) -> BuiltPage {
    let (title, author, id) = {
        let session = context.editor.session().borrow();
        let book = &session.manifest().book;
        let author = book.author.clone().unwrap_or_default();
        (book.title.clone(), author, book.id)
    };
    let own = kept(context.library.publishing()).manuscript;
    let book = kept(context.library.book_publishing(id));

    let name = entry(&gettext("Name"), own.name.as_deref(), &author);
    let address = entry(&gettext("Address"), own.address.as_deref(), "");
    let phone = entry(&gettext("Phone"), own.phone.as_deref(), "");
    phone.set_input_purpose(gtk::InputPurpose::Phone);
    let email = entry(&gettext("Email"), own.email.as_deref(), "");
    email.set_input_purpose(gtk::InputPurpose::Email);
    let details = adw::PreferencesGroup::builder()
        .title(gettext("Your Details"))
        .description(gettext(
            "Printed on the title page. The same for all your books",
        ))
        .build();
    for row in [&name, &address, &phone, &email] {
        details.add(row);
    }

    let byline = entry(
        &gettext("Author on the Title Page"),
        book.byline.as_deref(),
        &author,
    );
    let header_name = entry(
        &gettext("Name in the Header"),
        book.header_name.as_deref(),
        &surname(&byline.text()),
    );
    follow(&header_name, &byline);
    let this_book = adw::PreferencesGroup::builder()
        .title(gettext("This Book"))
        .build();
    this_book.add(&byline);
    this_book.add(&header_name);

    let layout = adw::PreferencesGroup::builder()
        .title(gettext("Layout"))
        .build();
    let has_pdf = context.typst.is_some();
    let is_pdf = has_pdf && own.file.as_deref() == Some(Kind::Pdf.id());
    let kind = Rc::new(Cell::new(if is_pdf { Kind::Pdf } else { Kind::Word }));
    if has_pdf {
        let kind = Rc::clone(&kind);
        let choices = [Kind::Word, Kind::Pdf].map(|kind| (kind, kind.name()));
        layout.add(&choice_row(
            &gettext("File"),
            choices.to_vec(),
            usize::from(is_pdf),
            move |chosen| kind.set(chosen),
        ));
    }
    let used = own.font.as_deref().and_then(ManuscriptFont::from_id);
    let font = Rc::new(Cell::new(used.unwrap_or_default()));
    {
        let used = ManuscriptFont::ALL
            .iter()
            .position(|own| *own == font.get());
        let choices = ManuscriptFont::ALL.map(|font| (font, font_name(font)));
        let font = Rc::clone(&font);
        layout.add(&choice_row(
            &gettext("Font"),
            choices.to_vec(),
            used.unwrap_or(0),
            move |chosen| font.set(chosen),
        ));
    }
    let end = adw::SwitchRow::builder()
        .title(gettext("Write END After the Last Line"))
        .active(own.writes_end.unwrap_or(true))
        .build();
    layout.add(&end);

    let content = adw::PreferencesPage::new();
    for group in [&details, &this_book, &layout] {
        content.add(group);
    }
    let choices = Rc::new(move || {
        let text = |row: &adw::EntryRow| row.text().trim().to_owned();
        Choices {
            name: text(&name),
            address: text(&address),
            phone: text(&phone),
            email: text(&email),
            byline: text(&byline),
            header_name: text(&header_name),
            kind: kind.get(),
            font: font.get(),
            writes_end: end.is_active(),
        }
    });
    let subject = {
        let session = context.editor.session().borrow();
        gettext("{title}, {words}")
            .replace("{words}", &words(session.manuscript().story_words()))
            .replace("{title}", &title)
    };
    let keep = {
        let (library, choices) = (context.library.clone(), Rc::clone(&choices));
        move || keep(&library, id, &author, has_pdf, &choices())
    };
    let typst = context.typst.clone();
    BuiltPage {
        subject,
        content,
        keep: Box::new(keep),
        job: Box::new(move || Some(job(&title, typst.clone(), choices()))),
    }
}

/// The export of the book called `title` with `choices`.
fn job(title: &str, typst: Option<Typst>, choices: Choices) -> Job {
    let kind = choices.kind;
    Job {
        scope: Scope::Book,
        format: None,
        place: Place::File {
            name: file_name(&file_title(title, &gettext("Manuscript")), kind.id()),
            kind: kind.name(),
            media_type: kind.media_type(),
            extension: kind.id(),
        },
        start: Box::new(move |editor, path| {
            let manuscript = manuscript(editor, &choices)
                .ok_or_else(|| gettext("The book is no longer open."))?;
            let destination = Destination::chosen(path.to_path_buf());
            let typst = typst.clone().filter(|_| kind == Kind::Pdf);
            let run: Run = Box::new(move |cancel| {
                match typst {
                    Some(typst) => typst.export_manuscript(&manuscript, &destination, cancel),
                    None => manuscript.export_word(&destination, cancel),
                }
                .map(|_| ())
            });
            Ok(Work {
                run,
                done: Done::OpenFile(path.to_path_buf()),
            })
        }),
    }
}

fn manuscript(editor: &BookEditor, choices: &Choices) -> Option<ManuscriptFormat> {
    let publication = publication(editor, Scope::Book)?;
    let some = |text: &String| Some(text.clone()).filter(|text| !text.is_empty());
    let contact = [
        &choices.name,
        &choices.address,
        &choices.phone,
        &choices.email,
    ];
    Some(ManuscriptFormat {
        contact: contact.into_iter().filter_map(some).collect(),
        words: words(publication.manuscript.story_words()),
        byline: some(&choices.byline).map(|author| {
            // Translators: the line under the title of a manuscript.
            gettext("by {author}").replace("{author}", &author)
        }),
        header_name: some(&choices.header_name),
        font: choices.font,
        // Translators: the word that closes a manuscript.
        end: choices.writes_end.then(|| gettext("END")),
        publication,
    })
}

/// "about 48,000 words".
fn words(count: usize) -> String {
    let count = rounded_words(count);
    ngettext(
        "about {count} word",
        "about {count} words",
        u32::try_from(count).unwrap_or(u32::MAX),
    )
    .replace(
        "{count}",
        &grouped(u64::try_from(count).unwrap_or(u64::MAX)),
    )
}

/// The last word of the name of an author, which is what most headers have.
fn surname(author: &str) -> String {
    author
        .split_whitespace()
        .last()
        .unwrap_or_default()
        .to_owned()
}

/// Keeps the name in the header that of the author, until it is written by hand.
fn follow(header_name: &adw::EntryRow, byline: &adw::EntryRow) {
    let proposed = RefCell::new(surname(&byline.text()));
    let header_name = header_name.downgrade();
    byline.connect_changed(move |byline| {
        let next = surname(&byline.text());
        let before = proposed.replace(next.clone());
        if let Some(header_name) = header_name.upgrade() {
            if header_name.text() == before {
                header_name.set_text(&next);
            }
        }
    });
}

/// Remembers `choices`. A failure is printed: it must not stop the export.
/// `author` is that of the book, which Stesura proposes.
fn keep(library: &Library, id: Uuid, author: &str, has_pdf: bool, choices: &Choices) {
    let shared = library.change_publishing(|own| {
        let own = &mut own.manuscript;
        own.name = setting(&choices.name, author);
        own.address = setting(&choices.address, "");
        own.phone = setting(&choices.phone, "");
        own.email = setting(&choices.email, "");
        own.font = setting(choices.font.id(), ManuscriptFont::default().id());
        own.writes_end = (!choices.writes_end).then_some(false);
        // Another computer may have the compiler that this one has not.
        if has_pdf {
            own.file = setting(choices.kind.id(), Kind::Word.id());
        }
    });
    let of_book = library.change_book_publishing(id, |book| {
        book.byline = setting(&choices.byline, author);
        book.header_name = setting(&choices.header_name, &surname(&choices.byline));
    });
    for error in [shared, of_book].into_iter().filter_map(Result::err) {
        eprintln!("{}", error_text::message(&error));
    }
}

/// The names of the two fonts are the same in every language.
fn font_name(font: ManuscriptFont) -> String {
    match font {
        ManuscriptFont::TimesNewRoman => "Times New Roman".to_owned(),
        ManuscriptFont::Courier => "Courier".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_about_right_and_grouped() {
        assert_eq!(words(48_312), "about 48,000 words");
        assert_eq!(words(1), "about 1 word");
        assert_eq!(words(0), "about 0 words");
    }

    #[test]
    fn the_header_has_the_last_name() {
        assert_eq!(surname("Elena Maria Marini "), "Marini");
        assert_eq!(surname(""), "");
    }
}
