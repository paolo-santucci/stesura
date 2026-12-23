//! Native signal integration probe on synthetic books, not the live editor.

use crate::ui::projected_action::{self, ActionError};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use stesura_core::editing_session::{EditOutcome, EditSource, EditingSession, ProjectedGroup};
use stesura_core::storage::Library;
use stesura_core::Error;

pub(super) fn run(library: &Library) -> Result<(), Box<dyn std::error::Error>> {
    let mut book = library.create("Projected group smoke", "it-IT")?;
    let id = book.manifest.book.id;
    let chapter = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, chapter, "È🌱fine")?;
    let mut session = EditingSession::open(library.clone(), id)?;
    let projection = session.manuscript().project();
    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_text(&projection.text);

    let completed = observe(&buffer, session.begin_projected_group(&projection)?);
    buffer.begin_user_action();
    buffer.begin_user_action();
    let mut start = buffer.iter_at_offset(1);
    let mut end = buffer.iter_at_offset(2);
    buffer.delete(&mut start, &mut end);
    let mut insertion = buffer.iter_at_offset(1);
    buffer.insert(&mut insertion, "漢é");
    buffer.end_user_action();
    assert!(completed.borrow().is_none());
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È🌱fine");
    buffer.end_user_action();

    let group = completed.borrow_mut().take().unwrap().0?;
    let preview = group.preview();
    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
    assert_eq!(text.as_str(), preview.text.as_str());
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È🌱fine");
    let EditOutcome::Applied { caret, .. } =
        session.commit_projected_group(group, EditSource::Typing)?
    else {
        return Err("the staged group changed nothing".into());
    };
    assert_eq!(preview.offset(caret)?, usize::try_from(insertion.offset())?);
    // Recording touches memory only; the flush makes it durable.
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È🌱fine");
    session
        .flush_and_wait()
        .map_err(|failure| failure.to_string())?;
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È漢éfine");
    assert!(session.undo().map_err(|error| error.to_string())?.is_some());
    assert!(!session.can_undo());
    session
        .flush_and_wait()
        .map_err(|failure| failure.to_string())?;
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È🌱fine");
    assert!(session.redo().map_err(|error| error.to_string())?.is_some());
    session
        .flush_and_wait()
        .map_err(|failure| failure.to_string())?;
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È漢éfine");
    rejects_divergence(library)?;
    restores_rejected_selection(library)?;
    println!("Projected group smoke: GTK Unicode offsets, preview, durable commit and Undo/Redo");
    Ok(())
}

type Outcome = (
    Result<ProjectedGroup, ActionError>,
    projected_action::SelectionSnapshot,
);
type Completed = Rc<RefCell<Option<Outcome>>>;

// Supply a single staged action, so the static GTK callbacks never hold the
// editing session. The smoke alone owns and commits it.
fn observe(buffer: &gtk::TextBuffer, group: ProjectedGroup) -> Completed {
    let pending = RefCell::new(Some(group));
    let completed = Completed::default();
    let result = completed.clone();
    projected_action::connect(
        buffer,
        move || pending.take().ok_or(Error::StaleProjection),
        move |group, selection| {
            assert!(result.replace(Some((group, selection))).is_none());
        },
    );
    completed
}

fn rejects_divergence(library: &Library) -> Result<(), Box<dyn std::error::Error>> {
    let mut book = library.create("Protected separator smoke", "it-IT")?;
    let id = book.manifest.book.id;
    let first = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, first, "È")?;
    let second = library.append_chapter(&mut book, None, "漢")?;
    let session = EditingSession::open(library.clone(), id)?;
    let projection = session.manuscript().project();

    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_text(&projection.text);
    let completed = observe(&buffer, session.begin_projected_group(&projection)?);
    buffer.begin_user_action();
    let mut start = buffer.iter_at_offset(1);
    let mut end = buffer.iter_at_offset(2);
    buffer.delete(&mut start, &mut end);
    // Restoring the same visible text must not rehabilitate a divergent group.
    buffer.insert(&mut start, "\n");
    buffer.end_user_action();
    assert!(matches!(
        completed.borrow_mut().take().unwrap().0,
        Err(ActionError::BufferDiverged)
    ));

    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_text("Stale");
    let completed = observe(&buffer, session.begin_projected_group(&projection)?);
    buffer.begin_user_action();
    buffer.end_user_action();
    assert!(matches!(
        completed.borrow_mut().take().unwrap().0,
        Err(ActionError::BufferDiverged)
    ));
    let saved = library.load(id)?;
    assert_eq!(saved.chapter_prose(first)?, "È");
    assert_eq!(saved.chapter_prose(second)?, "漢");
    assert!(!session.can_undo());
    println!("Projected signal smoke: divergent and stale buffers rejected");
    Ok(())
}

fn restores_rejected_selection(library: &Library) -> Result<(), Box<dyn std::error::Error>> {
    let mut book = library.create("Selection recovery smoke", "it-IT")?;
    let id = book.manifest.book.id;
    let chapter = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, chapter, "È🌱")?;
    library.append_chapter(&mut book, None, "漢é")?;
    let session = EditingSession::open(library.clone(), id)?;
    let projection = session.manuscript().project();
    let buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    buffer.set_text(&projection.text);
    // The insertion mark is at the lower end of a backwards selection.
    buffer.select_range(&buffer.iter_at_offset(1), &buffer.iter_at_offset(4));
    let completed = observe(&buffer, session.begin_projected_group(&projection)?);
    buffer.begin_user_action();
    let mut start = buffer.iter_at_offset(1);
    let mut end = buffer.iter_at_offset(4);
    buffer.delete(&mut start, &mut end);
    buffer.end_user_action();
    let (candidate, selection) = completed.borrow_mut().take().unwrap();
    assert!(matches!(candidate, Err(ActionError::BufferDiverged)));

    // Only the owner may decide whether restoring the text is appropriate.
    buffer.set_text("");
    assert!(matches!(
        selection.restore(&buffer),
        Err(ActionError::SelectionOutsideBuffer)
    ));
    buffer.set_text(&projection.text);
    selection.restore(&buffer)?;
    assert_eq!(buffer.cursor_position(), 1);
    let (start, end) = buffer.selection_bounds().unwrap();
    assert_eq!((start.offset(), end.offset()), (1, 4));
    assert_eq!(library.load(id)?.chapter_prose(chapter)?, "È🌱");
    assert!(!session.can_undo());
    println!("Projected selection smoke: rejected action preserves backwards selection");
    Ok(())
}
