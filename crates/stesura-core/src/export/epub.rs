//! EPUB 3: a book that flows, for e-readers and stores (EXP-01).
//!
//! One file for each page, so that a reader opens a chapter at a time, and one
//! navigation document, which is also the generated Contents when the book has that
//! page. The fonts and sizes are left to the reader; the initials and the page size
//! of the printed book do not apply.

use super::archive::Archive;
use super::markup::{list, section, Dialect, STYLE};
use super::printed::{contents, pages, Entry, Page};
use super::process::ExportError;
use super::publication::Publication;
use super::xml::escape;
use crate::cover::PictureKind;
use crate::page_kind::{ChapterKind, PageGroup};

const CONTAINER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="EPUB/package.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>
"#;

const COVER_STYLE: &str = "\
body.cover { margin: 0; padding: 0; text-align: center; }
body.cover img { max-width: 100%; max-height: 100%; }
";

/// The bytes of the EPUB of `publication`, changed at `modified` (RFC 3339, in UTC).
/// `cover` is a PNG, JPEG or WebP picture, kept as it is; anything else is left out.
///
/// # Errors
/// [`ExportError::Working`] when the archive cannot be made.
pub(super) fn write(
    publication: &Publication,
    cover: Option<&[u8]>,
    modified: &str,
) -> Result<Vec<u8>, ExportError> {
    let pages = pages(publication);
    let cover = cover.and_then(|picture| Some((PictureKind::of(picture)?, picture)));
    let book = Book {
        publication,
        language: publication.language_tag(),
        pages: &pages,
        cover: cover.map(|(kind, _)| kind),
    };
    let mut archive = Archive::new();
    // First and as it is: programs read the type of the file at this place.
    archive.store("mimetype", b"application/epub+zip")?;
    archive.add("META-INF/container.xml", CONTAINER.as_bytes())?;
    archive.add("EPUB/package.opf", book.package(modified).as_bytes())?;
    archive.add("EPUB/nav.xhtml", book.navigation().as_bytes())?;
    archive.add("EPUB/style.css", format!("{STYLE}{COVER_STYLE}").as_bytes())?;
    if let Some((kind, picture)) = cover {
        archive.store(&format!("EPUB/{}", cover_file(kind)), picture)?;
        archive.add("EPUB/cover.xhtml", book.cover(kind).as_bytes())?;
    }
    if publication.has_title_page {
        archive.add("EPUB/title.xhtml", book.title_page().as_bytes())?;
    }
    for (index, page) in pages.iter().enumerate() {
        if page.kind == ChapterKind::Contents {
            continue;
        }
        let name = page.heading.bookmark.as_deref();
        let markup = section(Dialect::Epub, page, "page", 1, None);
        let document = book.document(name.unwrap_or(&publication.title), "", &markup);
        archive.add(&format!("EPUB/{}", file(index)), document.as_bytes())?;
    }
    archive.finish()
}

/// The file of the page at `index`.
fn file(index: usize) -> String {
    format!("page-{:04}.xhtml", index + 1)
}

/// The file of a cover of format `kind`.
fn cover_file(kind: PictureKind) -> String {
    format!("cover.{}", kind.extension())
}

/// What the files of one EPUB are made from.
struct Book<'a> {
    publication: &'a Publication,
    language: String,
    pages: &'a [Page],
    /// The format of the cover, when there is one.
    cover: Option<PictureKind>,
}

impl Book<'_> {
    fn document(&self, title: &str, body_class: &str, body: &str) -> String {
        let class = if body_class.is_empty() {
            String::new()
        } else {
            format!(" class=\"{body_class}\"")
        };
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n\
             <html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" \
             lang=\"{language}\" xml:lang=\"{language}\">\n\
             <head>\n<title>{}</title>\n<link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/>\n</head>\n\
             <body{class}>\n{body}</body>\n</html>\n",
            escape(title),
            language = self.language,
        )
    }

    fn cover(&self, kind: PictureKind) -> String {
        let title = &self.publication.title;
        let body = format!(
            "<section epub:type=\"cover\">\n<img src=\"{}\" alt=\"{}\" role=\"doc-cover\"/>\n</section>\n",
            cover_file(kind),
            escape(title)
        );
        self.document(title, "cover", &body)
    }

    fn title_page(&self) -> String {
        let title = &self.publication.title;
        let author = self
            .publication
            .author
            .as_deref()
            .map_or_else(String::new, |author| {
                format!("<p class=\"author\">{}</p>\n", escape(author))
            });
        let body = format!(
            "<section class=\"title-page\" epub:type=\"titlepage\">\n<h1>{}</h1>\n{author}</section>\n",
            escape(title)
        );
        self.document(title, "", &body)
    }

    /// The list a reader shows, and the places it can jump to by itself.
    fn navigation(&self) -> String {
        let title = &self.publication.title;
        let mut entries = contents(self.pages);
        if entries.is_empty() {
            // A story without a heading: the list may not be empty, so its one
            // entry is the story.
            entries.push(Entry {
                page: self.first_of_story(),
                text: title,
                is_nested: false,
            });
        }
        let shown = self
            .pages
            .iter()
            .find(|page| page.kind == ChapterKind::Contents);
        let heading = shown
            .and_then(|page| page.heading.title.as_deref())
            .map_or_else(String::new, |title| format!("<h1>{}</h1>\n", escape(title)));
        let entries = list(&entries, file);
        let mut landmarks = String::new();
        // The words of this list are for programs: no reader shows them.
        let mut landmark = |kind: &str, href: &str| {
            landmarks.push_str(&format!(
                "<li><a epub:type=\"{kind}\" href=\"{href}\">{}</a></li>\n",
                escape(title)
            ));
        };
        if self.cover.is_some() {
            landmark("cover", "cover.xhtml");
        }
        if self.publication.has_title_page {
            landmark("titlepage", "title.xhtml");
        }
        if shown.is_some() {
            landmark("toc", "nav.xhtml");
        }
        if !self.pages.is_empty() {
            landmark("bodymatter", &file(self.first_of_story()));
        }
        let body = format!(
            "<nav id=\"toc\" epub:type=\"toc\" role=\"doc-toc\">\n{heading}{entries}</nav>\n\
             <nav epub:type=\"landmarks\" hidden=\"hidden\">\n<ol>\n{landmarks}</ol>\n</nav>\n"
        );
        self.document(title, "", &body)
    }

    /// The first page after those at the front, where a reader opens the book.
    fn first_of_story(&self) -> usize {
        let is_story = |page: &Page| page.kind.group() != PageGroup::Front;
        self.pages.iter().position(is_story).unwrap_or(0)
    }

    /// The package document: metadata, every file, and the order of reading.
    fn package(&self, modified: &str) -> String {
        let publication = self.publication;
        let mut metadata = format!(
            "<dc:identifier id=\"id\">urn:uuid:{}</dc:identifier>\n<dc:title>{}</dc:title>\n\
             <dc:language>{}</dc:language>\n",
            publication.id.hyphenated(),
            escape(&publication.title),
            self.language,
        );
        if let Some(author) = &publication.author {
            metadata.push_str(&format!(
                "<dc:creator id=\"author\">{}</dc:creator>\n\
                 <meta refines=\"#author\" property=\"role\" scheme=\"marc:relators\">aut</meta>\n",
                escape(author)
            ));
        }
        metadata.push_str(&format!(
            "<meta property=\"dcterms:modified\">{modified}</meta>\n"
        ));
        let accessibility = [
            ("accessMode", "textual"),
            ("accessModeSufficient", "textual"),
            ("accessibilityFeature", "readingOrder"),
            ("accessibilityFeature", "structuralNavigation"),
            ("accessibilityFeature", "tableOfContents"),
            ("accessibilityFeature", "displayTransformability"),
            ("accessibilityHazard", "none"),
        ];
        for (property, value) in accessibility {
            metadata.push_str(&format!(
                "<meta property=\"schema:{property}\">{value}</meta>\n"
            ));
        }
        let mut manifest =
            "<item id=\"style\" href=\"style.css\" media-type=\"text/css\"/>\n".to_owned();
        let mut spine = String::new();
        let mut add = |id: &str, href: &str, properties: &str, is_read: bool| {
            manifest.push_str(&format!(
                "<item id=\"{id}\" href=\"{href}\" media-type=\"application/xhtml+xml\"{properties}/>\n"
            ));
            if is_read {
                spine.push_str(&format!("<itemref idref=\"{id}\"/>\n"));
            }
        };
        if self.cover.is_some() {
            add("cover", "cover.xhtml", "", true);
        }
        if publication.has_title_page {
            add("title", "title.xhtml", "", true);
        }
        let mut is_listed = false;
        for (index, page) in self.pages.iter().enumerate() {
            if page.kind != ChapterKind::Contents {
                add(&format!("page-{}", index + 1), &file(index), "", true);
            } else if !is_listed {
                // Where the author put the Contents, the navigation is read.
                add("nav", "nav.xhtml", " properties=\"nav\"", true);
                is_listed = true;
            }
        }
        if !is_listed {
            add("nav", "nav.xhtml", " properties=\"nav\"", false);
        }
        if let Some(kind) = self.cover {
            manifest.push_str(&format!(
                "<item id=\"cover-image\" href=\"{}\" media-type=\"{}\" properties=\"cover-image\"/>\n",
                cover_file(kind),
                kind.media_type()
            ));
        }
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"id\" xml:lang=\"{}\">\n\
             <metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n{metadata}</metadata>\n\
             <manifest>\n{manifest}</manifest>\n<spine>\n{spine}</spine>\n</package>\n",
            self.language
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::archive::files;
    use super::super::printed::tests::*;
    use super::*;

    const MODIFIED: &str = "2026-12-27T20:00:00Z";

    /// The text of the file `name` of the EPUB of `book`.
    fn part(book: &Publication, cover: Option<&[u8]>, name: &str) -> String {
        let bytes = write(book, cover, MODIFIED).unwrap();
        let found = files(&bytes).into_iter().find(|file| file.0 == name);
        String::from_utf8(found.unwrap_or_else(|| panic!("no {name}")).1).unwrap()
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

    #[test]
    fn a_picture_of_the_author_is_the_cover_as_it_is() {
        let jpeg: &[u8] = b"\xff\xd8\xffsynthetic";
        let bytes = write(&rich_book(), Some(jpeg), MODIFIED).unwrap();
        let files = files(&bytes);
        let kept = files.iter().find(|file| file.0 == "EPUB/cover.jpg");
        assert_eq!(kept.unwrap().1, jpeg);
        let package = part(&rich_book(), Some(jpeg), "EPUB/package.opf");
        assert!(package.contains("href=\"cover.jpg\" media-type=\"image/jpeg\""));
        assert!(part(&rich_book(), Some(jpeg), "EPUB/cover.xhtml").contains("src=\"cover.jpg\""));
        assert!(!part(&rich_book(), Some(b"no picture"), "EPUB/package.opf").contains("cover"));
    }

    #[test]
    fn the_type_of_the_file_is_the_first_thing_in_it() {
        let bytes = write(&rich_book(), None, MODIFIED).unwrap();
        // A local header of 30 bytes, the name, no extra field, then the text.
        assert_eq!(&bytes[28..30], [0, 0]);
        assert_eq!(&bytes[30..58], b"mimetypeapplication/epub+zip");
    }

    #[test]
    fn every_file_is_in_the_manifest_and_the_pages_are_read_in_order() {
        let book = rich_book();
        let bytes = write(&book, Some(PNG), MODIFIED).unwrap();
        let package = part(&book, Some(PNG), "EPUB/package.opf");
        for (name, _) in files(&bytes) {
            let Some(name) = name.strip_prefix("EPUB/") else {
                continue;
            };
            let count = package.matches(&format!("href=\"{name}\"")).count();
            assert_eq!(count, usize::from(name != "package.opf"), "{name}");
        }
        let order: Vec<&str> = package
            .split("<itemref idref=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect();
        assert_eq!(
            order,
            ["cover", "title", "page-1", "nav", "page-3", "page-4", "page-5", "page-6", "page-7"]
        );
    }

    #[test]
    fn the_metadata_name_the_book_and_its_author() {
        let package = part(&rich_book(), None, "EPUB/package.opf");
        for line in [
            "<dc:title>Il ponte &amp; l'&quot;acqua&quot;</dc:title>",
            "<dc:creator id=\"author\">Anna &lt;Rossi&gt;</dc:creator>",
            "<dc:language>it-IT</dc:language>",
            "urn:uuid:00000000-0000-0000-0000-000000000000",
            "<meta property=\"dcterms:modified\">2026-12-27T20:00:00Z</meta>",
        ] {
            assert!(package.contains(line), "{line}\nin\n{package}");
        }
        assert!(!package.contains("cover"), "{package}");
        let mut anonymous = rich_book();
        anonymous.author = None;
        assert!(!part(&anonymous, None, "EPUB/package.opf").contains("creator"));
        assert!(!part(&anonymous, None, "EPUB/title.xhtml").contains("author"));
    }

    #[test]
    fn a_story_without_a_heading_is_its_own_contents() {
        use crate::page_kind::ChapterKind::*;
        let mut story = publication(&[
            (Dedication, heading(None, None), "A te.\n"),
            (Chapter, heading(None, None), "Era notte.\n"),
        ]);
        story.has_title_page = false;
        let navigation = part(&story, None, "EPUB/nav.xhtml");
        assert!(
            navigation.contains("<ol>\n<li><a href=\"page-0002.xhtml\">Il ponte &amp; l'"),
            "{navigation}"
        );
        assert!(navigation.contains("epub:type=\"bodymatter\" href=\"page-0002.xhtml\""));
        assert!(!navigation.contains("title.xhtml"), "{navigation}");
    }

    #[test]
    fn the_same_book_gives_the_same_bytes_and_no_secret() {
        let book = rich_book();
        let bytes = write(&book, None, MODIFIED).unwrap();
        assert_eq!(bytes, write(&book, None, MODIFIED).unwrap());
        for (name, content) in files(&bytes) {
            let text = String::from_utf8(content).unwrap();
            assert!(
                !text.contains("chi parla") && !text.contains("0abc"),
                "{name}"
            );
        }
    }
}
