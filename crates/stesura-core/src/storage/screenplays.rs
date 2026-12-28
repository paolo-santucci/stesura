//! The screenplays of a library: a new one, and how long each is (SCR-01, GOA-04).

use super::{BookFormat, Library, Manifest};
use crate::document::model::{Block, Body, Inline, LineEnding, Paragraph, ParagraphStyle};
use crate::document::model::{ScriptElement, SectionMark, TitleField};
use crate::screenplay::counts::ScriptCounts;
use crate::screenplay::printed::printed;
use crate::Result;
use std::fs;
use std::time::SystemTime;
use uuid::Uuid;

/// What a new screenplay is made of.
#[derive(Clone, Copy, Debug)]
pub struct NewScreenplay<'a> {
    /// Its title in the library. The title page waits for one of its own.
    pub title: &'a str,
    /// The words over the name on the title page, such as "Written by".
    pub credit: &'a str,
    pub author: Option<&'a str>,
    /// The language of the text, as a BCP 47 tag.
    pub language: &'a str,
}

impl Library {
    /// Creates a screenplay with a title page and one empty line, and returns its
    /// identifier. The contact is that of the screenplay written last, so an author gives
    /// it once. It is on no shelf yet, as after [`Library::create`].
    ///
    /// # Errors
    /// As [`Library::create_screenplay`]. A screenplay that cannot be read gives no
    /// contact, and is no error here.
    pub fn new_screenplay(&self, new: &NewScreenplay) -> Result<Uuid> {
        let mut contact = self.last_contact();
        if contact.is_empty() {
            contact.push(String::new());
        }
        let line = |field, text: &str| (ScriptElement::Title(field), text.to_owned());
        let mut lines = vec![
            line(TitleField::Title, ""),
            line(TitleField::Credit, new.credit),
            line(TitleField::Author, new.author.unwrap_or_default()),
        ];
        lines.extend(contact.iter().map(|own| line(TitleField::Contact, own)));
        lines.push(line(TitleField::Draft, ""));
        lines.push((ScriptElement::Action, String::new()));
        let blocks = lines.into_iter().map(|(element, text)| {
            let content = match text.trim() {
                "" => Vec::new(),
                text => vec![Inline::Text(text.to_owned())],
            };
            Paragraph::new(ParagraphStyle::Script(element), content).map(Block::Paragraph)
        });
        let body = Body::new(
            SectionMark::Unmarked,
            blocks.collect::<Result<_>>()?,
            LineEnding::None,
        )?;
        self.create_screenplay(&body, new.title, new.author, new.language)
    }

    /// The pages of book `id` when it is a screenplay, and `None` when it is prose. A page
    /// is a minute too. Reads the whole text: call it off the main thread.
    ///
    /// # Errors
    /// Those of [`Library::load`] and [`Library::page_settings`].
    pub fn script_pages(&self, id: Uuid) -> Result<Option<usize>> {
        let book = self.load(id)?;
        if book.manifest.book.format != BookFormat::Screenplay {
            return Ok(None);
        }
        let style = self.page_settings()?.script;
        let document = book.document();
        let script = document.chapters().next();
        Ok(script.map(|script| ScriptCounts::of(script.body(), style).pages))
    }

    /// The lines of the contact on the title page of the screenplay written last that has
    /// one.
    fn last_contact(&self) -> Vec<String> {
        let books = self.list().map(|listing| listing.books).unwrap_or_default();
        let mut scripts: Vec<(SystemTime, Uuid)> = books
            .iter()
            .filter_map(|own| Some((self.script_written(&own.manifest)?, own.manifest.book.id)))
            .collect();
        scripts.sort_unstable_by(|a, b| b.cmp(a));
        let contact = |id| {
            let book = self.load(id).ok()?;
            let document = book.document();
            let lines = printed(document.chapters().next()?.body());
            let own = lines
                .iter()
                .filter(|line| line.element == ScriptElement::Title(TitleField::Contact));
            let own: Vec<String> = own.map(|line| line.text()).collect();
            own.iter()
                .any(|line| !line.trim().is_empty())
                .then_some(own)
        };
        // The newest first, and no further than the first one that has it.
        let found = scripts.into_iter().find_map(|(_, id)| contact(id));
        found.unwrap_or_default()
    }

    /// When the text of the screenplay of `manifest` was written; `None` for prose.
    fn script_written(&self, manifest: &Manifest) -> Option<SystemTime> {
        if manifest.book.format != BookFormat::Screenplay {
            return None;
        }
        let file = &manifest.chapters.first()?.file;
        let path = self.book_folder(manifest.book.id).join(file);
        fs::symlink_metadata(path).ok()?.modified().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fountain;
    use std::time::Duration;

    const NEW: NewScreenplay = NewScreenplay {
        title: "Untitled",
        credit: "Written by",
        author: Some("E. Marini"),
        language: "en",
    };

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    fn lines(library: &Library, id: Uuid) -> Vec<(ScriptElement, String)> {
        let book = library.load(id).unwrap();
        let document = book.document();
        let lines = printed(document.chapters().next().unwrap().body());
        lines.iter().map(|own| (own.element, own.text())).collect()
    }

    #[test]
    fn a_new_screenplay_has_a_title_page_and_a_line_to_write_on() {
        let (_root, library) = library();
        let id = library.new_screenplay(&NEW).unwrap();
        let title = ScriptElement::Title;
        assert_eq!(
            lines(&library, id),
            [
                (title(TitleField::Title), String::new()),
                (title(TitleField::Credit), "Written by".into()),
                (title(TitleField::Author), "E. Marini".into()),
                (title(TitleField::Contact), String::new()),
                (title(TitleField::Draft), String::new()),
                (ScriptElement::Action, String::new()),
            ]
        );
        assert_eq!(library.script_pages(id).unwrap(), Some(1));
    }

    #[test]
    fn the_contact_of_the_screenplay_written_last_is_on_the_next_one() {
        let (_root, library) = library();
        let script = |contact: &str| {
            let source = format!("Title: Tide\nContact:\n{contact}\n\nEXT. QUAY - DAY\n");
            let body = fountain::parse(&source);
            library
                .create_screenplay(&body, "Tide", None, "en")
                .unwrap()
        };
        let old = script("    Via Vecchia 1");
        script("    Via del Porto 9\n    Portoferraio");
        let none = library.new_screenplay(&NEW).unwrap();
        for (id, back) in [(old, 60), (none, 0)] {
            let manifest = library.load(id).unwrap().manifest;
            let path = library.book_folder(id).join(&manifest.chapters[0].file);
            let file = fs::File::options().write(true).open(path).unwrap();
            let time = SystemTime::now() - Duration::from_secs(back);
            file.set_modified(time).unwrap();
        }
        let id = library.new_screenplay(&NEW).unwrap();
        let contact = lines(&library, id).into_iter();
        let contact = contact.filter(|own| own.0 == ScriptElement::Title(TitleField::Contact));
        let contact: Vec<String> = contact.map(|own| own.1).collect();
        assert_eq!(contact, ["Via del Porto 9", "Portoferraio"]);
    }

    #[test]
    fn a_book_of_prose_has_no_pages_of_a_screenplay() {
        let (_root, library) = library();
        let book = library.create("La marea", "it").unwrap();
        assert_eq!(library.script_pages(book.manifest.book.id).unwrap(), None);
    }
}
