//! Page layout of text that is already broken into lines (PAG-01, PAG-02).
//!
//! The module knows no fonts and no widgets. A caller measures the lines of a
//! chapter, and [`Pagination`] says on which page each of them falls and where.
//! It never breaks, moves or drops text: the lines must cover the chapter from
//! its first scalar to its last, and a list that does not is refused.
//!
//! [`Pagination::reflow`] gives the same result as [`Pagination::full`] on the
//! same lines, and reuses the pages before and after an edit to get there
//! (NFR-01, risk R-06).

mod incremental;
mod line_pages;

pub use incremental::{Pagination, Reuse};
pub use line_pages::{facing_position, LayoutError, Line, PlacedLine, Side};
