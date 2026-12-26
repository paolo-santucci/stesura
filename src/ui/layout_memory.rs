//! Opens a book with the panes, the page layout and the zoom of the last one (OPT-04).
//!
//! The settings are this computer's, in one file for every book. They are read when a
//! book opens and written when it is left, and only if something changed.

use std::cell::RefCell;

use stesura_core::storage::DeviceSettings;
use stesura_core::window_layout::{WindowLayout, Zoom};

use super::book_editor::BookEditor;
use super::error_text;
use super::hosts::page_host::CONTINUOUS;

/// The file and what it held when the open book was opened.
pub(super) struct LayoutMemory {
    device: DeviceSettings,
    /// `None` while the file cannot be read: then it is not written either.
    kept: RefCell<Option<WindowLayout>>,
}

impl LayoutMemory {
    pub(super) fn new(device: DeviceSettings) -> Self {
        Self {
            device,
            kept: RefCell::new(None),
        }
    }

    /// Gives the book that has just opened the layout of the last one. A file that
    /// cannot be read must not stop the book: the error is printed.
    pub(super) fn restore(&self, editor: &BookEditor) {
        let layout = match self.device.window_layout() {
            Ok(layout) => layout,
            Err(error) => {
                eprintln!("{}", error_text::message(&error));
                self.kept.replace(None);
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
        self.kept.replace(Some(layout));
    }

    /// Writes the layout of the book that is being left. A failure is printed: the
    /// next book opens as this one did, and no text is concerned.
    pub(super) fn keep(&self, editor: &BookEditor) {
        let mut kept = self.kept.borrow_mut();
        let Some(before) = kept.as_ref() else {
            return;
        };
        let page = editor.page();
        let mut layout = before.clone();
        // A narrow window closes the panes by itself: that is no choice.
        if let Some((book, margin)) = page.project.docked_panes() {
            (layout.book_pane, layout.margin_pane) = (book, margin);
        }
        let shown = page.hosts.pages.shown();
        layout.page_layout = (shown != CONTINUOUS).then(|| shown.to_owned());
        for (id, zoom) in page.hosts.pages.zooms() {
            layout.zooms.insert(id.to_owned(), Zoom::new(zoom));
        }
        layout.zooms.retain(|_, zoom| *zoom != Zoom::new(1.0));
        if layout == *before {
            return;
        }
        // The library and other windows have entries of their own there: only the zooms
        // of this book's layouts are changed.
        let written = self.device.change_window_layout(|on_disk| {
            on_disk.book_pane = layout.book_pane;
            on_disk.margin_pane = layout.margin_pane;
            on_disk.page_layout.clone_from(&layout.page_layout);
            for (id, _) in page.hosts.pages.zooms() {
                match layout.zooms.get(id) {
                    Some(zoom) => on_disk.zooms.insert(id.to_owned(), *zoom),
                    None => on_disk.zooms.remove(id),
                };
            }
        });
        match written {
            Ok(written) => *kept = Some(written),
            Err(error) => eprintln!("{}", error_text::message(&error)),
        }
    }
}
