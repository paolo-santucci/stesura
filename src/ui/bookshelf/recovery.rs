//! Opening a book from the shelf, and the prompt for a book whose last save was
//! interrupted (FR-26). The prompt is in the page, above the shelves.

use std::rc::Rc;

use gettextrs::{gettext, pgettext};
use gtk::prelude::*;
use uuid::Uuid;

use crate::ui::error_text::message;
use crate::ui::library_text;
use crate::ui::smoke::keyboard::{report, Line, Status};
use crate::ui::window::Workspace;

/// The hidden prompt: what recovery does, Cancel and Recover.
pub(in crate::ui) struct RecoveryPrompt {
    content: gtk::Box,
    pub(in crate::ui) cancel: gtk::Button,
    pub(in crate::ui) confirm: gtk::Button,
}

impl RecoveryPrompt {
    pub(super) fn new() -> Self {
        let explanation = gtk::Label::new(Some(&gettext(
            "Finish the recorded save? Recovery stops if conflicting changes are detected. You can cancel without changing the book.",
        )));
        explanation.set_wrap(true);
        explanation.set_xalign(0.0);
        let cancel = gtk::Button::with_mnemonic(&pgettext("button", "_Cancel"));
        cancel.set_widget_name("cancel-recovery");
        let confirm = gtk::Button::with_mnemonic(&gettext("_Recover save"));
        confirm.set_widget_name("recover");
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        buttons.append(&cancel);
        buttons.append(&confirm);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content.set_margin_start(8);
        content.append(&explanation);
        content.append(&buttons);
        content.set_visible(false);
        Self {
            content,
            cancel,
            confirm,
        }
    }

    pub(in crate::ui) fn widget(&self) -> &gtk::Box {
        &self.content
    }
}

pub(super) fn connect(state: &Rc<Workspace>) {
    let weak = Rc::downgrade(state);
    state.shelf.recovery.confirm.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.recover_selected();
        }
    });
    let weak = Rc::downgrade(state);
    state.shelf.recovery.cancel.connect_clicked(move |_| {
        if let Some(state) = weak.upgrade() {
            state.cancel_pending_recovery();
        }
    });
}

impl Workspace {
    /// Opens book `id`, or asks first when its last save was interrupted.
    pub(in crate::ui) fn open_book(self: &Rc<Self>, id: Uuid) {
        self.clear_recovery();
        match self.library_of(id).has_pending_save(id) {
            Ok(true) => {
                self.recovery_id.set(Some(id));
                self.shelf.say(&gettext(
                    "This book has an interrupted save. Review the recovery action below.",
                ));
                self.shelf.recovery.content.set_visible(true);
                self.shelf.recovery.cancel.grab_focus();
                report(Line::Status(Status::RecoveryRequired));
                return;
            }
            Ok(false) => {}
            Err(error) => {
                self.shelf.say(&message(&error));
                return;
            }
        }
        if let Err(error) = self.enter_book(id) {
            self.shelf.say(&message(&error));
        }
    }

    pub(super) fn clear_recovery(&self) {
        self.recovery_id.set(None);
        self.shelf.recovery.content.set_visible(false);
    }

    pub(in crate::ui) fn cancel_pending_recovery(&self) {
        let id = self.recovery_id.get();
        self.clear_recovery();
        self.shelf.say(&gettext(
            "Recovery postponed. The book and recovery record have not been changed.",
        ));
        self.shelf.focus_book(id);
        report(Line::Status(Status::RecoveryPostponed));
    }

    fn recover_selected(self: &Rc<Self>) {
        if self.current.borrow().is_some() {
            return;
        }
        let Some(id) = self.recovery_id.get() else {
            return;
        };
        match self.library_of(id).recover_pending(id) {
            Ok(outcome) => {
                self.clear_recovery();
                self.refresh_library();
                // `recovery_text` words every `RecoveryOutcome`, with no wildcard.
                self.shelf.say(&library_text::recovery_text(outcome));
                self.shelf.focus_book(Some(id));
                report(Line::Status(Status::Recovered));
            }
            Err(error) => self.shelf.say(
                &gettext("Recovery stopped. The recovery record is retained: {reason}")
                    .replace("{reason}", &message(&error)),
            ),
        }
    }
}
