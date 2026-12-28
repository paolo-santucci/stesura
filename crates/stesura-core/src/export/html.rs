//! One web page with the whole text and its look inside, which opens in any browser
//! and asks nothing of the network (EXP-01).

use super::markup::{list, section, Dialect, STYLE};
use super::printed::{contents, pages};
use super::publication::Publication;
use super::xml::escape;
use crate::page_kind::ChapterKind;

/// What an e-reader does by itself and a browser does not.
const PAGE_STYLE: &str = "\
:root { color-scheme: light dark; }
body { max-width: 34em; margin: 0 auto; padding: 2em 1.25em 6em; font-family: Georgia, serif; font-size: 1.125rem; line-height: 1.55; }
";

/// The web page of `publication`.
pub(super) fn write(publication: &Publication) -> String {
    let pages = pages(publication);
    let id = |index: usize| format!("page-{}", index + 1);
    let title = escape(&publication.title);
    let author = publication.author.as_deref().map(escape);
    let mut head = String::new();
    if let Some(author) = &author {
        head.push_str(&format!("<meta name=\"author\" content=\"{author}\"/>\n"));
    }
    let mut body = String::new();
    if publication.has_title_page {
        let author = author.map(|author| format!("<p class=\"author\">{author}</p>\n"));
        body.push_str(&format!(
            "<header class=\"title-page\">\n<h1>{title}</h1>\n{}</header>\n",
            author.unwrap_or_default()
        ));
    }
    // The title of the book is over the chapters, and a Part over its own.
    let top = if publication.has_title_page { 2 } else { 1 };
    for (index, page) in pages.iter().enumerate() {
        let contents = (page.kind == ChapterKind::Contents).then(|| {
            let entries = list(&contents(&pages), |index| format!("#{}", id(index)));
            format!("<nav>\n{entries}</nav>\n")
        });
        let level = top + usize::from(page.is_in_part);
        body.push_str(&section(
            Dialect::Web,
            page,
            &id(index),
            level,
            contents.as_deref(),
        ));
    }
    format!(
        "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\"/>\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/>\n\
         <title>{title}</title>\n{head}<style>\n{PAGE_STYLE}{STYLE}</style>\n</head>\n\
         <body>\n<main>\n{body}</main>\n</body>\n</html>\n",
        publication.language_tag(),
    )
}

#[cfg(test)]
mod tests {
    use super::super::printed::tests::*;
    use super::*;

    #[test]
    fn the_book_is_one_page_with_links_inside_it() {
        let page = write(&rich_book());
        for part in [
            "<html lang=\"it-IT\">",
            "<h1>Il ponte &amp; l'&quot;acqua&quot;</h1>",
            "<meta name=\"author\" content=\"Anna &lt;Rossi&gt;\"/>",
            "<h2>Indice</h2>\n<nav>\n<ol>\n<li><a href=\"#page-3\">Prologo</a>",
            "<section id=\"page-5\" role=\"doc-chapter\">\n<h3>",
            "href=\"#note-1\"",
        ] {
            assert!(page.contains(part), "{part}\nin\n{page}");
        }
        assert!(!page.contains("epub:") && !page.contains("http"), "{page}");
        assert!(
            !page.contains("chi parla") && !page.contains("0abc"),
            "{page}"
        );
        for target in page.split("href=\"#").skip(1) {
            let id = target.split('"').next().unwrap();
            assert_eq!(page.matches(&format!(" id=\"{id}\"")).count(), 1, "{id}");
        }
    }

    #[test]
    fn a_chapter_alone_starts_with_its_own_heading() {
        let mut chapter = publication(&[(
            ChapterKind::Chapter,
            heading(Some("Capitolo tre"), None),
            "Uno.\n",
        )]);
        chapter.has_title_page = false;
        let page = write(&chapter);
        assert!(page.contains("<h1><span class=\"number\">Capitolo tre</span></h1>"));
        assert!(!page.contains("title-page\">"), "{page}");
    }
}
