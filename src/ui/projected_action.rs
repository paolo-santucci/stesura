//! Collect native GTK user-action signals into a temporary domain group.
//! This adapter never modifies the buffer, writes storage, or commits history.

use gtk::prelude::*;
use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use stesura_core::editing_session::{ProjectedEdit, ProjectedGroup};

/// The native insertion and selection-bound offsets before a user action.
/// These offsets are valid only for the corresponding original projection.
#[derive(Clone, Copy)]
pub(super) struct SelectionSnapshot {
    cursor: i32,
    anchor: i32,
}

impl SelectionSnapshot {
    fn capture(buffer: &gtk::TextBuffer) -> Self {
        let cursor = buffer.cursor_position();
        let anchor = match buffer.selection_bounds() {
            Some((start, end)) if start.offset() == cursor => end.offset(),
            Some((start, _)) => start.offset(),
            None => cursor,
        };
        Self { cursor, anchor }
    }

    /// Restore the selection after the owner has reconciled the original text.
    /// This does not restore text, change history or write storage.
    ///
    /// # Errors
    /// Returns an error without changing the selection if either offset is
    /// outside the current buffer.
    pub(super) fn restore(self, buffer: &gtk::TextBuffer) -> io::Result<()> {
        let count = buffer.char_count();
        if !(0..=count).contains(&self.cursor) || !(0..=count).contains(&self.anchor) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Selection is outside the reconciled GTK buffer",
            ));
        }
        buffer.select_range(
            &buffer.iter_at_offset(self.cursor),
            &buffer.iter_at_offset(self.anchor),
        );
        Ok(())
    }
}

type Active = RefCell<Option<(io::Result<ProjectedGroup>, SelectionSnapshot)>>;

/// Capture the outermost GTK user action. The owner supplies a fresh staged
/// group and receives either a reconciled candidate or an error, together with
/// the original selection for explicit owner-directed reconciliation. Programmatic
/// changes outside user actions are ignored; the owner must reconcile them
/// before beginning another action. No buffer rollback is performed here.
pub(super) fn connect(
    buffer: &gtk::TextBuffer,
    begin: impl Fn() -> io::Result<ProjectedGroup> + 'static,
    finish: impl Fn(io::Result<ProjectedGroup>, SelectionSnapshot) + 'static,
) {
    let active = Rc::new(Active::default());

    let state = active.clone();
    buffer.connect_begin_user_action(move |buffer| {
        let selection = SelectionSnapshot::capture(buffer);
        let candidate = begin().and_then(|group| {
            reconcile(buffer, &group)?;
            Ok(group)
        });
        *state.borrow_mut() = Some((candidate, selection));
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
        let Some((candidate, _)) = current.as_mut() else {
            return;
        };
        let Ok(group) = candidate else {
            return;
        };
        if let Err(error) = reconcile(buffer, group) {
            *candidate = Err(error);
        }
    });

    buffer.connect_end_user_action(move |buffer| {
        let candidate = active.borrow_mut().take();
        if let Some((candidate, selection)) = candidate {
            finish(
                candidate.and_then(|group| {
                    reconcile(buffer, &group)?;
                    Ok(group)
                }),
                selection,
            );
        }
    });
}

fn record(active: &Active, start: i32, end: i32, replacement: &str) {
    let mut current = active.borrow_mut();
    let Some((candidate, _)) = current.as_mut() else {
        return;
    };
    let Ok(group) = candidate else {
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
        *candidate = Err(error);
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
