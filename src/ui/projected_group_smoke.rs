//! Native buffer offset integration probe; not a production signal adapter.

use gtk::prelude::*;
use stesura::editing_session::{EditingSession, ProjectedEdit};
use stesura::manuscript::Manuscript;
use stesura::storage::Library;

pub(super) fn run(library: &Library) -> Result<(), Box<dyn std::error::Error>> {
    let mut book = library.create("Projected group smoke", "it-IT")?;
    let id = book.manifest.book.id;
    let chapter = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, chapter, "È🌱fine")?;
    let mut session = EditingSession::open(library, id)?;
    let projection = Manuscript::from_book(session.book())?.project();
    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_text(&projection.text);

    let mut group = session.begin_projected_group(&projection)?;
    buffer.begin_user_action();
    let mut start = buffer.iter_at_offset(1);
    let mut end = buffer.iter_at_offset(2);
    group.replace(&ProjectedEdit {
        start: usize::try_from(start.offset())?,
        end: usize::try_from(end.offset())?,
        replacement: "",
    })?;
    buffer.delete(&mut start, &mut end);
    let mut insertion = buffer.iter_at_offset(1);
    let offset = usize::try_from(insertion.offset())?;
    group.replace(&ProjectedEdit {
        start: offset,
        end: offset,
        replacement: "漢é",
    })?;
    buffer.insert(&mut insertion, "漢é");
    buffer.end_user_action();

    let preview = group.preview();
    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
    assert_eq!(text.as_str(), preview.text.as_str());
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È🌱fine");
    let caret = session.commit_projected_group(group)?.unwrap();
    assert_eq!(preview.offset(caret)?, usize::try_from(insertion.offset())?);
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È漢éfine");
    assert!(session.undo()?);
    assert!(!session.can_undo());
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È🌱fine");
    assert!(session.redo()?);
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È漢éfine");
    println!("Projected group smoke: GTK Unicode offsets, preview, durable commit and Undo/Redo");
    Ok(())
}
