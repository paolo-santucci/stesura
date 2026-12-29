//! The page "Paperback for KDP" of the export dialog (EXP-05, EXP-06; mockup 75).
//!
//! It writes the inside pages and the cover into a folder. It says nowhere that Amazon
//! will take them: Amazon checks both files when they are uploaded.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::gdk;
use stesura_core::export::{isbn_digits, CoverFront, Destination, Paper, Paperback, Trim, Typst};
use stesura_core::storage::{AuthorPages, BookCovers, Library};
use uuid::Uuid;

use super::book_editor::BookEditor;
use super::choice_row::choice_row;
use super::cover::CoverText;
use super::error_text;
use super::export_job::{Done, Job, Place, Work};
use super::export_page::{entry, kept, setting, BuiltPage, ExportPage, PageContext};
use super::exported_cover::ExportedCover;
use super::hosts::Owner;
use super::output_tools::{publication, Scope};
use super::paperback_words::{author_page, fiction_notice, free_places, one_line, review_page};

/// The resolution that KDP asks for in a picture, in points per inch.
const COVER_PPI: f64 = 300.0;

/// The page, for a build that finds the Typst compiler.
pub(super) const PAPERBACK: ExportPage = ExportPage {
    id: "paperback",
    owner: Owner::Shell,
    order: 200,
    title: || gettext("Paperback for KDP"),
    subtitle: || gettext("Inside pages and cover, ready for Amazon"),
    build,
};

/// What the author set, as the files need it.
#[derive(Clone)]
struct Choices {
    trim: Trim,
    paper: Paper,
    isbn: String,
    also_by: String,
    links: String,
    asks_for_review: bool,
    has_fiction_notice: bool,
}

fn build(context: &PageContext) -> BuiltPage {
    let (title, author, id) = {
        let session = context.editor.session().borrow();
        let book = &session.manifest().book;
        (book.title.clone(), book.author.clone(), book.id)
    };
    let own = kept(context.library.book_publishing(id));
    let shared = kept(context.library.publishing());
    let key = author.clone().unwrap_or_default();
    let of_author = shared.authors.get(&key).cloned().unwrap_or_default();
    let proposed = one_line(&other_titles(&context.library, id, author.as_deref()));

    let used = own.trim.as_deref().and_then(Trim::from_id);
    let used = used.unwrap_or_default();
    let names = Trim::ALL.map(trim_name);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let trim = adw::ComboRow::builder()
        .title(gettext("Trim Size"))
        .model(&gtk::StringList::new(&names))
        .selected(position(&Trim::ALL, used))
        .build();
    let used = own.paper.as_deref().and_then(Paper::from_id);
    let paper = Rc::new(Cell::new(used.unwrap_or_default()));
    let paper_row = {
        let choices = Paper::ALL.map(|paper| (paper, paper_name(paper)));
        let used = Paper::ALL.iter().position(|one| *one == paper.get());
        let paper = Rc::clone(&paper);
        choice_row(
            &pgettext("of a printed book", "Paper"),
            choices.to_vec(),
            used.unwrap_or(0),
            move |chosen| paper.set(chosen),
        )
    };
    paper_row.set_subtitle(&gettext("Decides the width of the spine"));
    let isbn = entry(&gettext("ISBN"), own.isbn.as_deref(), "");
    isbn.connect_changed(mark_isbn);
    mark_isbn(&isbn);
    let book = group(
        &gettext("Book"),
        &gettext("Two PDF files: the inside pages and the cover"),
        &[trim.upcast_ref(), paper_row.upcast_ref(), isbn.upcast_ref()],
    );

    let also_by = entry(
        &gettext("Also by the Author"),
        of_author.also_by.as_deref(),
        &proposed,
    );
    let links = entry(&gettext("Links"), of_author.links.as_deref(), "");
    let review = switch(
        &gettext("Ask for a Review"),
        &gettext("A short text after the last chapter"),
        own.asks_for_review.unwrap_or(false),
    );
    let same = match &author {
        Some(author) => gettext("Links and titles are the same for all the books of {author}")
            .replace("{author}", author),
        None => gettext("Links and titles are the same for all the books without an author"),
    };
    let back = group(
        &gettext("Pages at the Back"),
        &same,
        &[
            also_by.upcast_ref(),
            links.upcast_ref(),
            review.upcast_ref(),
        ],
    );

    let notice = switch(
        &gettext("Fiction Notice"),
        &gettext("“This is a work of fiction…”"),
        own.has_fiction_notice.unwrap_or(true),
    );
    let copyright = group(&gettext("Copyright Page"), "", &[notice.upcast_ref()]);

    let content = adw::PreferencesPage::new();
    for group in [&book, &back, &copyright] {
        content.add(group);
    }
    content.add(
        &adw::PreferencesGroup::builder()
            .description(gettext("Amazon checks both files when you upload them."))
            .build(),
    );

    let choices = {
        let isbn = isbn.clone();
        Rc::new(move || Choices {
            trim: chosen(&trim),
            paper: paper.get(),
            isbn: isbn.text().trim().to_owned(),
            also_by: also_by.text().trim().to_owned(),
            links: links.text().trim().to_owned(),
            asks_for_review: review.is_active(),
            has_fiction_notice: notice.is_active(),
        })
    };
    let keep = {
        let (library, choices) = (context.library.clone(), Rc::clone(&choices));
        move || keep(&library, id, &key, &proposed, &choices())
    };
    let (typst, library) = (context.typst.clone(), context.library.clone());
    BuiltPage {
        subject: title,
        content,
        keep: Box::new(keep),
        job: Box::new(move || {
            if !is_isbn(&isbn.text()) {
                isbn.grab_focus();
                return None;
            }
            Some(job(typst.clone()?, library.clone(), choices()))
        }),
    }
}

/// The export of the book with `choices`, into a folder.
fn job(typst: Typst, library: Library, choices: Choices) -> Job {
    Job {
        scope: Scope::Book,
        format: None,
        place: Place::Folder,
        start: Box::new(move |editor, folder| {
            let (paperback, picture) = paperback(editor, &library, &choices)
                .ok_or_else(|| gettext("The cover of this book could not be drawn."))?;
            let [inside, cover] = free_places(folder, &paperback.publication.title);
            let destinations = [&inside, &cover].map(|path| Destination::chosen(path.clone()));
            let typst = typst.clone();
            let run = move |cancel: &_| {
                let mut paperback = paperback;
                let picture = picture.into_front();
                paperback.cover = CoverFront {
                    picture: picture.save_to_png_bytes().to_vec(),
                    ground: left_edge(&picture),
                };
                let [inside, cover] = &destinations;
                typst
                    .export_paperback(&paperback, inside, cover, cancel)
                    .map(|_| ())
            };
            Ok(Work {
                run: Box::new(run),
                done: Done::OpenFolder {
                    message: gettext("Inside pages and cover exported to “{folder}”")
                        .replace("{folder}", &folder_name(folder)),
                    file: inside,
                },
            })
        }),
    }
}

/// The book with `choices`, and the front of its cover, which is not packed yet. `None`
/// when there is no window to draw it with.
fn paperback(
    editor: &BookEditor,
    library: &Library,
    choices: &Choices,
) -> Option<(Paperback, ExportedCover)> {
    let publication = publication(editor, Scope::Book)?;
    let (width, height) = choices.trim.inches();
    #[allow(clippy::cast_possible_truncation)]
    let pixels = |inches: f64| (inches * COVER_PPI).round() as i32;
    let renderer = editor.view().native()?.renderer()?;
    let text = CoverText::of_book(editor.session().borrow().manifest(), &BookCovers::default());
    let size = (pixels(width), pixels(height));
    let picture = ExportedCover::draw(text, (library, editor.id), &renderer, size)?;

    let isbn = (!choices.isbn.is_empty()).then(|| format!("ISBN {}", choices.isbn));
    let notice = choices.has_fiction_notice.then(fiction_notice);
    let after_story = choices
        .asks_for_review
        .then(|| review_page(&publication.title));
    let last = author_page(
        publication.author.as_deref(),
        &choices.also_by,
        &choices.links,
    );
    let paperback = Paperback {
        publication,
        trim: choices.trim,
        paper: choices.paper,
        copyright: notice.into_iter().chain(isbn).collect(),
        after_story,
        last,
        cover: CoverFront::default(),
    };
    Some((paperback, picture))
}

/// The mean colour of the left edge of `picture`, which the spine goes on with.
fn left_edge(picture: &gdk::Texture) -> [u8; 3] {
    let mut download = gdk::TextureDownloader::new(picture);
    download.set_format(gdk::MemoryFormat::R8g8b8a8);
    let (pixels, stride) = download.download_bytes();
    let mut sums = [0_u32; 3];
    let mut rows = 0;
    for pixel in pixels.chunks(stride).filter_map(|row| row.get(..3)) {
        for (sum, part) in sums.iter_mut().zip(pixel) {
            *sum += u32::from(*part);
        }
        rows += 1;
    }
    sums.map(|sum| u8::try_from(sum / rows.max(1)).unwrap_or(u8::MAX))
}

/// Remembers `choices`, for this book and for the others of the author `key`. A failure
/// is printed: it must not stop the export.
fn keep(library: &Library, id: Uuid, key: &str, proposed: &str, choices: &Choices) {
    let for_book = library.change_book_publishing(id, |book| {
        book.trim = setting(choices.trim.id(), Trim::default().id());
        book.paper = setting(choices.paper.id(), Paper::default().id());
        book.isbn = setting(&choices.isbn, "");
        book.asks_for_review = choices.asks_for_review.then_some(true);
        book.has_fiction_notice = (!choices.has_fiction_notice).then_some(false);
    });
    let for_author = library.change_publishing(|own| {
        let pages = AuthorPages {
            also_by: setting(&choices.also_by, proposed),
            links: setting(&choices.links, ""),
        };
        // An author with nothing set needs no entry.
        if own.authors.contains_key(key) || pages != AuthorPages::default() {
            own.authors.insert(key.to_owned(), pages);
        }
    });
    for error in [for_book, for_author].into_iter().filter_map(Result::err) {
        eprintln!("{}", error_text::message(&error));
    }
}

/// The titles of the other books of `author` in the library, in the order of the
/// alphabet. None for a library that cannot be read: the author writes them.
fn other_titles(library: &Library, id: Uuid, author: Option<&str>) -> Vec<String> {
    let Some(author) = author else {
        return Vec::new();
    };
    let books = library.list().map(|listing| listing.books);
    books
        .unwrap_or_default()
        .into_iter()
        .map(|book| book.manifest.book)
        .filter(|book| book.id != id && book.author.as_deref() == Some(author))
        .map(|book| book.title)
        .collect()
}

fn is_isbn(text: &str) -> bool {
    text.trim().is_empty() || isbn_digits(text).is_some()
}

/// Says on the row itself that the number cannot be an ISBN.
fn mark_isbn(row: &adw::EntryRow) {
    if is_isbn(&row.text()) {
        row.remove_css_class("error");
        row.set_title(&gettext("ISBN"));
    } else {
        row.add_css_class("error");
        row.set_title(&gettext("ISBN: check the digits"));
    }
}

fn switch(title: &str, subtitle: &str, is_on: bool) -> adw::SwitchRow {
    adw::SwitchRow::builder()
        .title(title)
        .subtitle(subtitle)
        .active(is_on)
        .build()
}

fn group(title: &str, description: &str, rows: &[&gtk::Widget]) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(title)
        .description(gtk::glib::markup_escape_text(description))
        .build();
    for row in rows {
        group.add(*row);
    }
    group
}

fn trim_name(trim: Trim) -> String {
    let (width, height) = trim.inches();
    // A number of a size in inches is written with a point in every language.
    gettext("{width} × {height} inches")
        .replace("{width}", &width.to_string())
        .replace("{height}", &height.to_string())
}

fn paper_name(paper: Paper) -> String {
    match paper {
        Paper::Cream => gettext("Cream"),
        Paper::White => gettext("White"),
    }
}

fn position<T: PartialEq>(all: &[T], used: T) -> u32 {
    let position = all.iter().position(|own| *own == used);
    position
        .and_then(|index| u32::try_from(index).ok())
        .unwrap_or(0)
}

fn chosen(row: &adw::ComboRow) -> Trim {
    let index = usize::try_from(row.selected()).unwrap_or(usize::MAX);
    Trim::ALL.get(index).copied().unwrap_or_default()
}

fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .unwrap_or(folder.as_os_str())
        .to_string_lossy()
        .into_owned()
}
