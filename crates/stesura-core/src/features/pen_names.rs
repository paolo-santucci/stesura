//! Pen Names and Bound Shelves (LIB-05, BND-01 to BND-04, Duplicate of LIB-04): the
//! commands of the bookshelf for an author who signs with more than one name, and for a
//! shelf published as one book.

use super::{translatable, FeatureDescriptor, Platform};

/// The descriptor of the module. Its commands are those of the bookshelf, so the window
/// of a book gets no action.
pub(super) const DESCRIPTOR: FeatureDescriptor = FeatureDescriptor {
    id: "pen-names",
    label: translatable("Pen Names and Bound Shelves"),
    description: translatable(
        "Shelves for each name you write under, copies of a book, and a shelf as one book",
    ),
    platforms: &[Platform::GnomeDesktop],
    actions: &[],
};
