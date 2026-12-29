//! The front cover in the files of an export: the author's own picture when the shelf
//! shows it, else the generated cover (COV-02, EXP-01, EXP-06). A painted cover stays on
//! the shelf, as in NEO.
//!
//! Drawing needs a window and the main thread, reading and packing a picture take time.
//! So the generated cover is drawn at once, and the file of the author is read by the
//! thread that writes the export.

use gtk::prelude::*;
use gtk::{gdk, glib, gsk};
use stesura_core::cover::PictureKind;
use stesura_core::storage::{CoverChoice, Library};
use uuid::Uuid;

use super::cover::{Art, Cover, CoverText};

/// The cover of a book before its picture is read.
pub(super) struct ExportedCover {
    library: Library,
    book: Uuid,
    /// The generated cover, also for a picture that cannot be read, as on the shelf.
    drawn: gdk::MemoryTexture,
}

impl ExportedCover {
    /// The cover with `text` of `book` in `library`, `width` by `height` pixels.
    /// `renderer` is the one of a window on screen. `None` when it cannot be drawn.
    pub(super) fn draw(
        text: CoverText,
        (library, book): (&Library, Uuid),
        renderer: &gsk::Renderer,
        (width, height): (i32, i32),
    ) -> Option<Self> {
        let text = CoverText {
            picture: None,
            ..text
        };
        Some(Self {
            library: library.clone(),
            book,
            drawn: Cover::generated(text).picture(renderer, width, height)?,
        })
    }

    /// The bytes of the author's picture, when the shelf shows it.
    fn own(&self) -> Option<Vec<u8>> {
        let covers = self.library.book_covers(self.book).ok()?;
        match covers.shown() {
            Some((CoverChoice::Picture, file)) => {
                self.library.read_book_cover(self.book, file).ok()
            }
            _ => None,
        }
    }

    /// The file for an EPUB: that of the author as it is, or a PNG.
    pub(super) fn into_file(self) -> Vec<u8> {
        let drawn = || self.drawn.save_to_png_bytes().to_vec();
        match self.own() {
            // Many e-readers do not know WebP.
            Some(bytes) if PictureKind::of(&bytes) == Some(PictureKind::Webp) => {
                gdk::Texture::from_bytes(&glib::Bytes::from_owned(bytes))
                    .map_or_else(|_| drawn(), |picture| picture.save_to_png_bytes().to_vec())
            }
            Some(bytes) => bytes,
            None => drawn(),
        }
    }

    /// The front of a printed cover in the size it was drawn with. The picture of the
    /// author fills it, and what goes past its proportions is cut at both sides.
    pub(super) fn into_front(self) -> gdk::Texture {
        let pixels = |length: i32| usize::try_from(length).unwrap_or_default();
        let size = (pixels(self.drawn.width()), pixels(self.drawn.height()));
        let own = self.own().and_then(|bytes| Art::filling(bytes, size));
        own.map_or_else(|| self.drawn.upcast(), Art::into_texture)
    }
}
