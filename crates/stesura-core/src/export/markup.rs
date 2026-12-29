//! Printed pages as HTML, in a spelling that is XHTML too, for the web page and
//! for the EPUB.

use super::printed::{Entry, Page, Piece, Run};
use super::xml::escape;
use crate::document::model::Mark;
use crate::page_kind::ChapterKind;

/// The look of both formats. The reader of a book chooses font, size and colours,
/// so none of them is here.
pub(super) const STYLE: &str = "\
.title-page { text-align: center; margin: 20% 0; }
.author { text-align: center; text-indent: 0; }
h1, h2, h3 { text-align: center; font-weight: normal; line-height: 1.3; margin: 3em 0 2em; hyphens: none; -webkit-hyphens: none; }
.number { font-size: 0.7em; letter-spacing: 0.12em; text-transform: uppercase; }
p { margin: 0; text-align: justify; text-indent: 1.5em; hyphens: auto; -webkit-hyphens: auto; }
p.flush { text-indent: 0; }
.centred p { text-align: center; text-indent: 0; }
p.left { text-align: left; }
p.center { text-align: center; }
p.right { text-align: right; }
p.justify { text-align: justify; }
p.scene-break { margin: 1.5em 0; text-align: center; text-indent: 0; }
p.verse, p.kept { margin: 1.4em 2.5em; text-align: left; text-indent: 0; hyphens: none; -webkit-hyphens: none; }
p.kept { margin-left: 0; margin-right: 0; }
pre.game-box { margin: 1.4em 0; padding: 0.8em 1em; border: 1px solid; font-family: monospace; font-size: 0.9em; white-space: pre-wrap; }
a.note { font-size: 0.75em; line-height: 0; vertical-align: super; text-decoration: none; }
.footnotes { margin-top: 2em; border-top: 1px solid; padding-top: 0.5em; font-size: 0.9em; }
.footnotes p { text-indent: 0; }
nav ol { list-style: none; padding-left: 0; }
nav ol ol { padding-left: 1.5em; }
";

/// Who reads the markup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dialect {
    /// A web page, which has no `epub:type`.
    #[cfg(feature = "more-exports")]
    Web,
    Epub,
}

impl Dialect {
    /// The attribute that tells an e-reader what an element is.
    fn epub_type(self, word: &str) -> String {
        match self {
            #[cfg(feature = "more-exports")]
            Self::Web => String::new(),
            Self::Epub => format!(" epub:type=\"{word}\""),
        }
    }
}

/// A page as a `section`: its heading as `h<level>`, its text and then its
/// footnotes. `contents` is the list that stands on a generated page.
pub(super) fn section(
    dialect: Dialect,
    page: &Page,
    id: &str,
    level: usize,
    contents: Option<&str>,
) -> String {
    let (kind, role) = semantics(page.kind);
    let mut markup = format!("<section id=\"{id}\"");
    if let Some(kind) = kind {
        markup.push_str(&dialect.epub_type(kind));
    }
    if let Some(role) = role {
        markup.push_str(&format!(" role=\"{role}\""));
    }
    if page.kind.is_centred() {
        markup.push_str(" class=\"centred\"");
    }
    markup.push_str(">\n");
    let number = page.heading.number.as_deref();
    let number = number.map(|line| format!("<span class=\"number\">{}</span>", escape(line)));
    let lines: Vec<String> = number
        .into_iter()
        .chain(page.heading.title.as_deref().map(escape))
        .collect();
    if !lines.is_empty() {
        markup.push_str(&format!("<h{level}>{}</h{level}>\n", lines.join("<br/>")));
    }
    markup.push_str(contents.unwrap_or_default());
    let mut notes = String::new();
    for piece in &page.pieces {
        markup.push_str(&self::piece(dialect, piece, &mut notes));
    }
    if !notes.is_empty() {
        markup.push_str(&format!(
            "<section class=\"footnotes\"{}>\n{notes}</section>\n",
            dialect.epub_type("footnotes")
        ));
    }
    markup.push_str("</section>\n");
    markup
}

/// What a page is, in the words of EPUB and of accessibility.
fn semantics(kind: ChapterKind) -> (Option<&'static str>, Option<&'static str>) {
    match kind {
        ChapterKind::Chapter | ChapterKind::UnnumberedChapter => {
            (Some("chapter"), Some("doc-chapter"))
        }
        ChapterKind::Part => (Some("part"), Some("doc-part")),
        ChapterKind::Prologue => (Some("prologue"), Some("doc-prologue")),
        ChapterKind::Epilogue => (Some("epilogue"), Some("doc-epilogue")),
        ChapterKind::Copyright => (Some("copyright-page"), None),
        ChapterKind::Dedication => (Some("dedication"), Some("doc-dedication")),
        ChapterKind::Epigraph => (Some("epigraph"), Some("doc-epigraph")),
        ChapterKind::Acknowledgments => (Some("acknowledgments"), Some("doc-acknowledgments")),
        ChapterKind::Contents | ChapterKind::AboutTheAuthor | ChapterKind::Screenplay => {
            (None, None)
        }
    }
}

/// The markup of `piece`; its footnotes are added to `notes`.
fn piece(dialect: Dialect, piece: &Piece, notes: &mut String) -> String {
    match piece {
        Piece::Paragraph {
            is_indented,
            alignment,
            runs,
            ..
        } => {
            let mut classes = Vec::new();
            if !is_indented {
                classes.push("flush");
            }
            classes.extend(alignment.map(|alignment| alignment.word()));
            let class = if classes.is_empty() {
                String::new()
            } else {
                format!(" class=\"{}\"", classes.join(" "))
            };
            format!("<p{class}>{}</p>\n", inline(dialect, runs, notes))
        }
        Piece::Verse(lines) => {
            let lines: Vec<String> = lines
                .iter()
                .map(|line| inline(dialect, line, notes))
                .collect();
            format!("<p class=\"verse\">{}</p>\n", lines.join("<br/>\n"))
        }
        Piece::SceneBreak => "<p class=\"scene-break\" role=\"separator\">* * *</p>\n".to_owned(),
        // The first line break after the tag is not part of the text in HTML; in
        // XHTML it is, so there is none and a box that starts blank gets a space.
        Piece::GameBox(lines) => {
            let text = lines.join("\n");
            let space = if text.starts_with('\n') { " " } else { "" };
            format!("<pre class=\"game-box\">{space}{}</pre>\n", escape(&text))
        }
        Piece::Kept(lines) => {
            let lines: Vec<String> = lines.iter().map(|line| escape(line)).collect();
            format!("<p class=\"kept\">{}</p>\n", lines.join("<br/>\n"))
        }
    }
}

fn inline(dialect: Dialect, runs: &[Run], notes: &mut String) -> String {
    let mut markup = String::new();
    for run in runs {
        match run {
            Run::Text(text) | Run::Kept(text) => markup.push_str(&escape(text)),
            Run::Marked(mark, children) => {
                let tag = match mark {
                    Mark::Emphasis => "em",
                    Mark::Strong => "strong",
                    Mark::Underline => "u",
                    Mark::Strike => "s",
                };
                markup.push_str(&format!(
                    "<{tag}>{}</{tag}>",
                    inline(dialect, children, notes)
                ));
            }
            Run::Footnote { number, words } => {
                markup.push_str(&format!(
                    "<a class=\"note\"{} role=\"doc-noteref\" \
                     id=\"ref-{number}\" href=\"#note-{number}\">{number}</a>",
                    dialect.epub_type("noteref")
                ));
                // A footnote holds no footnote.
                let words = inline(dialect, words, &mut String::new());
                notes.push_str(&format!(
                    "<aside id=\"note-{number}\"{} role=\"doc-footnote\">\
                     <p><a role=\"doc-backlink\" href=\"#ref-{number}\">{number}</a> {words}</p></aside>\n",
                    dialect.epub_type("footnote")
                ));
            }
        }
    }
    markup
}

/// `entries` as a list of links, those of a Part under it. `href` gives the
/// address of the page at an index. Empty without entries.
pub(super) fn list(entries: &[Entry<'_>], href: impl Fn(usize) -> String) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let mut markup = "<ol>".to_owned();
    // Whether the item before is open, and whether a list is open in it.
    let (mut is_open, mut is_inside) = (false, false);
    for entry in entries {
        match (is_inside, entry.is_nested) {
            (false, true) => markup.push_str("\n<ol>"),
            (true, true) => markup.push_str("</li>"),
            (true, false) => markup.push_str("</li>\n</ol>\n</li>"),
            (false, false) if is_open => markup.push_str("</li>"),
            (false, false) => {}
        }
        is_inside = entry.is_nested;
        is_open = true;
        markup.push_str(&format!(
            "\n<li><a href=\"{}\">{}</a>",
            href(entry.page),
            escape(entry.text)
        ));
    }
    markup.push_str(if is_inside {
        "</li>\n</ol>\n</li>\n</ol>\n"
    } else {
        "</li>\n</ol>\n"
    });
    markup
}

#[cfg(test)]
mod tests {
    use super::super::printed::{contents, pages, tests::*};
    use super::*;

    #[test]
    fn the_alignment_of_the_book_is_on_its_paragraphs() {
        let pages = pages(&left_book());
        let markup = section(Dialect::Epub, &pages[1], "page-2", 1, None);
        for part in [
            "<p class=\"flush left\">Uno.</p>\n<p class=\"left\">Due.</p>\n",
            "<p class=\"flush\">Tre.</p>\n<p class=\"justify\">Quattro.</p>\n",
            "<p class=\"flush right\">Cinque.</p>",
        ] {
            assert!(markup.contains(part), "{part}\nin\n{markup}");
        }
    }

    #[test]
    fn each_piece_has_its_element() {
        let pages = pages(&rich_book());
        let markup = section(Dialect::Epub, &pages[4], "page-5", 2, None);
        for part in [
            "<section id=\"page-5\" epub:type=\"chapter\" role=\"doc-chapter\">\n\
             <h2><span class=\"number\">Capitolo uno</span><br/>A &amp; B</h2>\n",
            "<p class=\"flush\">Uno <em>due <strong>tre</strong></em> e <u>sotto</u> <s>via</s><a ",
            "<p>Due &lt; tre &amp; *quattro*.</p>",
            "* * *</p>\n<p class=\"flush\">Dopo.</p>\n<p class=\"flush\">Senza rientro.</p>\n\
             <p class=\"flush center\">Al centro</p>",
            "<p class=\"verse\">Un verso<a ",
            "<br/>\ne un altro</p>",
            "<pre class=\"game-box\">HP   10\n\n&lt;forza&gt;</pre>",
            "<p class=\"kept\">&gt; citato</p>\n<section class=\"footnotes\"",
            "href=\"#ref-1\">1</a> Una <em>nota</em> [1].</p></aside>",
        ] {
            assert!(markup.contains(part), "{part}\nin\n{markup}");
        }
    }

    #[test]
    fn a_dedication_is_centred_and_has_no_heading() {
        let pages = pages(&rich_book());
        assert_eq!(
            section(Dialect::Epub, &pages[0], "page-1", 2, None),
            "<section id=\"page-1\" epub:type=\"dedication\" role=\"doc-dedication\" \
             class=\"centred\">\n<p class=\"flush\">A <em>te</em>.</p>\n</section>\n"
        );
    }

    #[test]
    fn the_chapters_of_a_part_are_a_list_in_its_item() {
        let pages = pages(&rich_book());
        let markup = list(&contents(&pages), |page| format!("#{page}"));
        assert_eq!(
            markup.replace('\n', ""),
            "<ol><li><a href=\"#2\">Prologo</a></li>\
             <li><a href=\"#3\">Parte I – Il mare</a>\
             <ol><li><a href=\"#4\">Capitolo uno – A &amp; B</a></li>\
             <li><a href=\"#5\">Capitolo due</a></li></ol></li>\
             <li><a href=\"#6\">Epilogo</a></li></ol>"
        );
        assert_eq!(list(&[], |_| String::new()), "");
    }
}
