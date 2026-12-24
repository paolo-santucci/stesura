//! What the buttons of the save banner do (FR-63 to FR-65).
//!
//! The banner only shows the state; each button that is not "Show details" asks
//! the workspace for one session call, and the next poll of the flush pump
//! shows the result (FR-62). No call here runs by itself: every one is the
//! author's choice, and none is repeated automatically.

use std::rc::Rc;

use gtk::prelude::*;
use stesura_core::editing_session::Reconcile;

use super::book_editor::BookEditor;
use super::failure_text;
use super::save_banner::BannerAction;
use super::window::Workspace;

impl Workspace {
    /// Runs the action the author chose on the banner of the open book.
    pub(super) fn banner_action(self: &Rc<Self>, action: BannerAction) {
        let open = self.current.borrow().clone();
        let Some(editor) = open else {
            return;
        };
        match action {
            BannerAction::TryAgain => editor.pump().request_flush(),
            BannerAction::KeepMine => reconcile(&editor, Reconcile::KeepMine),
            BannerAction::ReloadAndReapply => reconcile(&editor, Reconcile::ReloadAndReapply),
            BannerAction::CopyAll => {
                let text = editor.session().borrow().manuscript().project().text;
                editor.view().clipboard().set_text(&text);
            }
            BannerAction::Reopen => self.reopen(&editor),
            // The banner answers this one itself.
            BannerAction::ShowDetails => {}
        }
    }

    /// 'Reopen book': recovers the session, closes it once its text is durable
    /// and opens the book again from disk. A recovery that fails keeps the book
    /// open, so the text can still be copied.
    fn reopen(self: &Rc<Self>, editor: &Rc<BookEditor>) {
        let recovered = editor.session().borrow_mut().retry_recovery();
        if let Err(failure) = recovered {
            (editor.page().toast)(&failure_text::storage_failure(&failure));
            editor.pump().rearm();
            editor.refresh_chrome();
            return;
        }
        let id = editor.id;
        self.close_book(move |state| state.open_book(id));
    }
}

/// 'Keep my text' and 'Load the file and reapply my edits': asks the session
/// to reconcile with the file that changed outside Stesura, then shows the text
/// it continues with. A failure keeps the session as it was and says so.
fn reconcile(editor: &Rc<BookEditor>, choice: Reconcile) {
    let result = editor.session().borrow_mut().reconcile(choice);
    match result {
        Ok(Some(reconciled)) => {
            editor.reload();
            (editor.page().toast)(&failure_text::reconciled(&reconciled));
        }
        Ok(None) => {}
        Err(failure) => (editor.page().toast)(&failure_text::storage_failure(&failure)),
    }
    editor.pump().rearm();
    editor.refresh_chrome();
}
