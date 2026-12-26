//! Opens a book with the panes, the page layout and the zoom of the last one (OPT-04).
//!
//! The settings are this computer's, in one file for every book. They are read when a
//! book opens and written when it is left, and only if something changed. What belongs
//! to another part of the application, such as the zoom of the library, stays.

use std::cell::Cell;

use stesura_core::storage::DeviceSettings;
use stesura_core::window_layout::Zoom;

use super::book_editor::BookEditor;
use super::error_text;
use super::hosts::page_host::CONTINUOUS;

/// The file, and whether it could be read when the open book was opened.
pub(super) struct LayoutMemory {
    device: DeviceSettings,
    /// A file that cannot be read is not written either.
    is_readable: Cell<bool>,
}

impl LayoutMemory {
    pub(super) fn new(device: DeviceSettings) -> Self {
        Self {
            device,
            is_readable: Cell::new(false),
        }
    }

    /// Gives the book that has just opened the layout of the last one. A file that
    /// cannot be read must not stop the book: the error is printed.
    pub(super) fn restore(&self, editor: &BookEditor) {
        let stored = self.device.window_layout();
        self.is_readable.set(stored.is_ok());
        let layout = match stored {
            Ok(layout) => layout,
            Err(error) => {
                eprintln!("{}", error_text::message(&error));
                return;
            }
        };
        let page = editor.page();
        page.project
            .show_panes(layout.book_pane, layout.margin_pane);
        let zooms = layout.zooms.iter();
        page.hosts.pages.restore(
            layout.page_layout.as_deref().unwrap_or(CONTINUOUS),
            zooms.map(|(id, zoom)| (id.as_str(), zoom.factor())),
        );
        let zooms = layout.zooms.iter();
        editor
            .zoom()
            .restore(zooms.map(|(id, zoom)| (id.as_str(), zoom.factor())));
    }

    /// Writes the layout of the book that is being left. A failure is printed: the
    /// next book opens as this one did, and no text is concerned.
    pub(super) fn keep(&self, editor: &BookEditor) {
        if !self.is_readable.get() {
            return;
        }
        let page = editor.page();
        let saved = self.device.change_window_layout(|layout| {
            // A narrow window closes the panes by itself: that is no choice.
            if let Some((book, margin)) = page.project.docked_panes() {
                (layout.book_pane, layout.margin_pane) = (book, margin);
            }
            let shown = page.hosts.pages.shown();
            layout.page_layout = (shown != CONTINUOUS).then(|| shown.to_owned());
            for (id, zoom) in page.hosts.pages.zooms() {
                layout.zooms.insert(id.to_owned(), Zoom::new(zoom));
            }
            for (id, zoom) in editor.zoom().others() {
                layout.zooms.insert(id.to_owned(), Zoom::new(zoom));
            }
            layout.zooms.retain(|_, zoom| *zoom != Zoom::new(1.0));
        });
        if let Err(error) = saved {
            eprintln!("{}", error_text::message(&error));
        }
    }
}
