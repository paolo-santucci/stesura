use super::docx::tests::document;
use super::*;
use crate::error::Error;
use crate::export::{CancelFlag, ChapterHeading, Destination, DocumentFormat, Publication};
use crate::markdown::parse_body;
use crate::page_style::PageSettings;
use crate::storage::Library;
use std::io;
use uuid::Uuid;

/// A file called `name` with `bytes`, and the folder it is in.
fn file(name: &str, bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(name);
    fs::write(&path, bytes).unwrap();
    (folder, path)
}

fn titles(found: &FoundManuscript) -> Vec<Option<String>> {
    let pages = found.pages.chapters().iter();
    pages.map(|page| page.title().map(str::to_owned)).collect()
}

#[test]
fn a_text_file_becomes_a_book_that_reads_the_same_from_the_disk() {
    let text = "Capitolo 1\n\nEra *notte*.\n\nCapitolo 2\n\nEra 3 < 4 giorno.\n";
    let (_folder, path) = file("Il lago.TXT", text.as_bytes());
    let found = FoundManuscript::read(&path).unwrap();
    assert_eq!(
        (found.title.as_str(), found.found_by),
        ("Il lago", FoundBy::Lines)
    );
    assert_eq!(titles(&found), [None, None]);

    let library = tempfile::tempdir().unwrap();
    let library = Library::open(library.path()).unwrap();
    let id = library
        .create_with_pages(&found.pages, &found.title, Some("Ada"), "it")
        .unwrap();
    let book = library.load(id).unwrap();
    assert_eq!(book.manifest.book.title, "Il lago");
    assert_eq!(book.manifest.book.author.as_deref(), Some("Ada"));
    let read: Vec<_> = book
        .document()
        .chapters()
        .map(|page| page.body().visible_text())
        .collect();
    assert_eq!(read, ["Era *notte*.", "Era 3 < 4 giorno."]);
    // The same pages make a second book, and the source is as it was.
    let again = library
        .create_with_pages(&found.pages, "Altro", None, "it")
        .unwrap();
    assert_ne!(
        library.load(again).unwrap().manifest.chapters[0].id,
        book.manifest.chapters[0].id
    );
    assert_eq!(fs::read(&path).unwrap(), text.as_bytes());
}

#[test]
fn a_book_without_a_title_is_not_written() {
    let (_folder, path) = file("a.txt", b"Era notte.");
    let found = FoundManuscript::read(&path).unwrap();
    let library = tempfile::tempdir().unwrap();
    let library = Library::open(library.path()).unwrap();
    let refused = library.create_with_pages(&found.pages, "  ", None, "it");
    assert!(matches!(refused, Err(Error::InvalidTitle)));
    assert!(library.list().unwrap().books.is_empty());
}

#[test]
fn a_word_document_and_a_markdown_file_give_the_same_pages() {
    let body = |title: &str, text: &str| {
        format!(
            "<w:p><w:pPr><w:pStyle w:val=\"Titolo1\"/></w:pPr><w:r><w:t>{title}</w:t></w:r></w:p>\
             <w:p><w:r><w:t xml:space=\"preserve\">{text}</w:t></w:r></w:p>"
        )
    };
    let word = format!(
        "{}{}",
        body("L’alba", "Era notte."),
        body("Il giorno", "Poi no.")
    );
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("libro.docx");
    io::copy(&mut document(&word), &mut fs::File::create(&path).unwrap()).unwrap();
    let word = FoundManuscript::read(&path).unwrap();
    let (_folder, path) = file(
        "libro.md",
        "# L’alba\n\nEra notte.\n\n# Il giorno\n\nPoi no.\n".as_bytes(),
    );
    let markdown = FoundManuscript::read(&path).unwrap();
    assert_eq!(
        titles(&word),
        [Some("L’alba".to_owned()), Some("Il giorno".to_owned())]
    );
    assert_eq!(titles(&word), titles(&markdown));
    for (one, other) in word.pages.chapters().iter().zip(markdown.pages.chapters()) {
        assert_eq!(one.body(), other.body());
    }
    assert_eq!(
        (word.found_by, markdown.found_by),
        (FoundBy::Headings, FoundBy::Headings)
    );
}

#[test]
fn files_that_are_no_manuscript_are_refused() {
    let read = |name: &str, bytes: &[u8]| {
        let (_folder, path) = file(name, bytes);
        FoundManuscript::read(&path).unwrap_err()
    };
    assert!(matches!(read("a.odt", b"x"), ImportError::UnknownFormat));
    assert!(matches!(read("a", b"x"), ImportError::UnknownFormat));
    assert!(matches!(
        read("Old Draft.DOC", b"x"),
        ImportError::OldFormat
    ));
    assert!(matches!(read("a.txt", b" \n\n "), ImportError::Empty));
    assert!(matches!(read("a.txt", b"a\0b"), ImportError::NotText));
    assert!(matches!(
        read("a.docx", b"Era notte."),
        ImportError::Damaged
    ));
    let large = vec![b'a'; usize::try_from(LARGEST_TEXT).unwrap() + 1];
    assert!(matches!(read("a.md", &large), ImportError::TooLarge));
    let folder = tempfile::tempdir().unwrap();
    assert!(matches!(
        FoundManuscript::read(&folder.path().join("no.txt")),
        Err(ImportError::Io(_))
    ));
    let named = folder.path().join("folder.txt");
    fs::create_dir(&named).unwrap();
    assert!(matches!(
        FoundManuscript::read(&named),
        Err(ImportError::Io(_))
    ));
}

#[test]
fn the_pages_with_a_list_or_a_table_are_named() {
    let text = "# Libro\n\ndi Ada\n\n- a\n\n## Uno\n\nx\n\n## Due\n\n- a\n- b\n\nx\n\n* c\n\n## Tre\n\n|a|b|\n|-|-|\n|c|d|\n";
    let (_folder, path) = file("a.md", text.as_bytes());
    let found = FoundManuscript::read(&path).unwrap();
    assert_eq!(titles(&found).len(), 4);
    assert_eq!(found.replaced, [0, 2, 3]);
    let row = "<w:tr><w:tc><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc></w:tr>";
    let heading = |text: &str| {
        format!(
            "<w:p><w:pPr><w:pStyle w:val=\"Titolo1\"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"
        )
    };
    let word = format!(
        "{}<w:p><w:r><w:t>x</w:t></w:r></w:p>{}<w:tbl>{row}</w:tbl>",
        heading("Uno"),
        heading("Due")
    );
    let path = path.with_extension("docx");
    io::copy(&mut document(&word), &mut fs::File::create(&path).unwrap()).unwrap();
    assert_eq!(FoundManuscript::read(&path).unwrap().replaced, [1]);
}

#[test]
fn a_book_with_contents_takes_the_other_pages_with_their_numbers() {
    let text = "# Uno\n\nx\n\n# Contents\n\nUno\n\n# Due\n\n- a\n";
    let (_folder, path) = file("a.md", text.as_bytes());
    let found = FoundManuscript::read(&path).unwrap();
    assert_eq!((titles(&found).len(), &found.replaced[..]), (3, &[2][..]));
    let found = found.without_contents().unwrap();
    assert_eq!((titles(&found).len(), &found.replaced[..]), (2, &[1][..]));

    let (_folder, path) = file("b.md", b"# A\n\nx\n\n# B\n\nx\n");
    let book = FoundManuscript::read(&path).unwrap().pages;
    let numbers = |index| -> Vec<Option<usize>> {
        let added = book.outline_of_added(&found.pages, index);
        added.iter().map(|page| page.role.number).collect()
    };
    assert_eq!(numbers(1), [Some(2), Some(3)]);
    assert_eq!(numbers(2), [Some(3), Some(4)]);
}

/// A book exported to Word, sent to an editor and brought back is the same book.
#[test]
fn an_exported_word_document_comes_back_as_the_same_book() {
    use ChapterKind::*;
    let heading = |number: Option<&str>, title: Option<&str>| ChapterHeading {
        bookmark: number.or(title).map(str::to_owned),
        number: number.map(str::to_owned),
        title: title.map(str::to_owned),
    };
    let text = "Uno *due **tre*** e [sotto]{.underline} ~~via~~^[Una *nota*.].\n\n\
                Due \\< tre & \\*quattro\\*.\n\n***\n\nDopo.\n\n[Al centro]{.center}\n\n\
                | Un verso\n| e un altro\n";
    let pages = [
        (Dedication, heading(None, None), "A *te*.\n"),
        (Contents, heading(None, Some("Indice")), ""),
        (Prologue, heading(Some("Prologo"), None), "Prima.\n"),
        (Part, heading(Some("Parte I"), Some("Il mare")), ""),
        (Chapter, heading(Some("Capitolo uno"), Some("A & B")), text),
        (
            Chapter,
            heading(Some("Capitolo due"), None),
            "Fine^[Tre.].\n",
        ),
        (Epilogue, heading(Some("Epilogo"), None), "Poi.\n"),
    ];
    let documents = pages.iter().map(|(kind, heading, text)| {
        let title = heading.title.clone().filter(|_| *kind != Contents);
        ChapterDocument::new(Uuid::new_v4(), title, parse_body(text.trim_end())).of_kind(*kind)
    });
    let book = Publication {
        id: Uuid::nil(),
        title: "Il ponte".to_owned(),
        author: Some("Anna Rossi".to_owned()),
        language: "it-IT".to_owned(),
        manuscript: Manuscript::new(documents.collect()).unwrap(),
        headings: pages.iter().map(|page| page.1.clone()).collect(),
        settings: PageSettings::default(),
        has_title_page: true,
    };
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("bozza.docx");
    let to = Destination::chosen(path.clone());
    DocumentFormat::Docx
        .export(&book, None, &to, &CancelFlag::default())
        .unwrap();

    let found = FoundManuscript::read(&path).unwrap();
    assert_eq!(found.title, "Il ponte");
    assert_eq!(found.author.as_deref(), Some("Anna Rossi"));
    assert_eq!(found.found_by, FoundBy::Headings);
    let (was, is) = (book.manuscript.chapters(), found.pages.chapters());
    let kinds: Vec<ChapterKind> = is.iter().map(|page| page.kind()).collect();
    // Nothing in the document says that the lines after the title page are a dedication.
    let mut expected: Vec<ChapterKind> = pages.iter().map(|page| page.0).collect();
    expected[0] = UnnumberedChapter;
    assert_eq!(kinds, expected);
    assert_eq!(is[0].body().visible_text(), "A te.");
    for (was, is) in was.iter().zip(is).skip(1) {
        assert_eq!((is.title(), is.body()), (was.title(), was.body()));
    }
}
