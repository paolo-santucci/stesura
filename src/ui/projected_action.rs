//! Collect native GTK user-action signals into a temporary domain group.
//! This adapter never modifies the buffer, writes storage, or commits history.

use gtk::prelude::*;
use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use stesura::editing_session::{ProjectedEdit, ProjectedGroup};

type Active = RefCell<Option<io::Result<ProjectedGroup>>>;

/// Capture the outermost GTK user action. The owner supplies a fresh staged
/// group and receives either a reconciled candidate or an error. Programmatic
/// changes outside user actions are ignored; the owner must reconcile them
/// before beginning another action. No buffer rollback is performed here.
pub(super) fn connect(
    buffer: &gtk::TextBuffer,
    begin: impl Fn() -> io::Result<ProjectedGroup> + 'static,
    finish: impl Fn(io::Result<ProjectedGroup>) + 'static,
) {
    let active = Rc::new(Active::default());

    let state = active.clone();
    buffer.connect_begin_user_action(move |buffer| {
        let candidate = begin().and_then(|group| {
            reconcile(buffer, &group)?;
            Ok(group)
        });
        *state.borrow_mut() = Some(candidate);
    });

    let state = active.clone();
    buffer.connect_insert_text(move |_, at, text| {
        record(&state, at.offset(), at.offset(), text);
    });

    let state = active.clone();
    buffer.connect_delete_range(move |_, start, end| {
        record(&state, start.offset(), end.offset(), "");
    });

    let state = active.clone();
    buffer.connect_changed(move |buffer| {
        // Signals for insert/delete precede their default handlers. Check the
        // resulting buffer before accepting offsets from any subsequent edit.
        let mut current = state.borrow_mut();
        if let Some(Ok(group)) = current.as_ref() {
            if let Err(error) = reconcile(buffer, group) {
                *current = Some(Err(error));
            }
        }
    });

    buffer.connect_end_user_action(move |buffer| {
        let candidate = active.borrow_mut().take();
        if let Some(candidate) = candidate {
            finish(candidate.and_then(|group| {
                reconcile(buffer, &group)?;
                Ok(group)
            }));
        }
    });
}

fn record(active: &Active, start: i32, end: i32, replacement: &str) {
    let mut current = active.borrow_mut();
    let Some(Ok(group)) = current.as_mut() else {
        return;
    };
    let result = (|| {
        let start = usize::try_from(start).map_err(io::Error::other)?;
        let end = usize::try_from(end).map_err(io::Error::other)?;
        group.replace(&ProjectedEdit {
            start,
            end,
            replacement,
        })
    })();
    if let Err(error) = result {
        *current = Some(Err(error));
    }
}

fn reconcile(buffer: &gtk::TextBuffer, group: &ProjectedGroup) -> io::Result<()> {
    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
    if text.as_str() != group.preview().text.as_str() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "GTK buffer diverged from manuscript projection",
        ));
    }
    Ok(())
}
