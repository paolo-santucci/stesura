//! Collect native GTK user-action signals into a temporary domain group.
//! This adapter never modifies the buffer, writes storage, or commits history.

use gtk::prelude::*;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use stesura_core::editing_session::{ProjectedEdit, ProjectedGroup};

/// Why a native user action produced no candidate, or a selection could not be
/// restored. Smoke-only for now, so no variant has a translated message.
#[derive(Debug)]
pub(super) enum ActionError {
    /// The domain refused the group or one of its replacements.
    Core(stesura_core::Error),
    /// A captured selection offset does not exist in the buffer.
    SelectionOutsideBuffer,
    /// The GTK text differs from the staged group's preview.
    BufferDiverged,
    /// A GTK offset is not a valid manuscript offset.
    OffsetOutOfRange,
}

impl From<stesura_core::Error> for ActionError {
    fn from(error: stesura_core::Error) -> Self {
        Self::Core(error)
    }
}

impl fmt::Display for ActionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Core(error) => return error.fmt(formatter),
            Self::SelectionOutsideBuffer => "the selection is outside the reconciled GTK buffer",
            Self::BufferDiverged => "the GTK buffer diverged from the manuscript projection",
            Self::OffsetOutOfRange => "a GTK offset is out of range",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for ActionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Core(error) => error.source(),
            _ => None,
        }
    }
}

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
    /// [`ActionError::SelectionOutsideBuffer`], leaving the selection unchanged,
    /// if either offset is outside the current buffer.
    pub(super) fn restore(self, buffer: &gtk::TextBuffer) -> Result<(), ActionError> {
        let count = buffer.char_count();
        if !(0..=count).contains(&self.cursor) || !(0..=count).contains(&self.anchor) {
            return Err(ActionError::SelectionOutsideBuffer);
        }
        buffer.select_range(
            &buffer.iter_at_offset(self.cursor),
            &buffer.iter_at_offset(self.anchor),
        );
        Ok(())
    }
}

type Active = RefCell<Option<(Result<ProjectedGroup, ActionError>, SelectionSnapshot)>>;

/// Capture the outermost GTK user action. The owner supplies a fresh staged
/// group and receives either a reconciled candidate or an error, together with
/// the original selection for explicit owner-directed reconciliation. Programmatic
/// changes outside user actions are ignored; the owner must reconcile them
/// before beginning another action. No buffer rollback is performed here.
pub(super) fn connect(
    buffer: &gtk::TextBuffer,
    begin: impl Fn() -> stesura_core::Result<ProjectedGroup> + 'static,
    finish: impl Fn(Result<ProjectedGroup, ActionError>, SelectionSnapshot) + 'static,
) {
    let active = Rc::new(Active::default());

    let state = active.clone();
    buffer.connect_begin_user_action(move |buffer| {
        let selection = SelectionSnapshot::capture(buffer);
        let candidate = begin().map_err(ActionError::from).and_then(|group| {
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
    let result = usize::try_from(start)
        .and_then(|start| Ok((start, usize::try_from(end)?)))
        .map_err(|_| ActionError::OffsetOutOfRange)
        .and_then(|(start, end)| {
            let edit = ProjectedEdit {
                start,
                end,
                replacement,
            };
            Ok(group.replace(&edit)?)
        });
    if let Err(error) = result {
        *candidate = Err(error);
    }
}

fn reconcile(buffer: &gtk::TextBuffer, group: &ProjectedGroup) -> Result<(), ActionError> {
    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
    if text.as_str() != group.preview().text.as_str() {
        return Err(ActionError::BufferDiverged);
    }
    Ok(())
}
