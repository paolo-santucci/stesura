//! Gives the font files of Stesura to Pango, for the page and everything drawn with
//! its fonts (EDT-04).

use std::sync::Once;

use gtk::prelude::*;
use stesura_core::fonts;

/// Set once the files were given to Pango.
static REGISTERED: Once = Once::new();

/// Registers every font file for this process; nothing is installed on the computer.
/// Needs GTK initialised, and comes before the first page. Later calls do nothing.
///
/// A file that cannot be read is named on stderr and left out: the fonts of the
/// system stand in for it, and the books stay readable.
pub(super) fn register() {
    REGISTERED.call_once(add_files);
}

fn add_files() {
    let Some(directory) = fonts::directory() else {
        eprintln!("The fonts of Stesura are not installed: the fonts of the system stand in.");
        return;
    };
    let files = match fonts::files(&directory) {
        Ok(files) => files,
        Err(error) => {
            eprintln!("The fonts of Stesura cannot be read: {error}");
            return;
        }
    };
    // The map that every widget draws its text with.
    let map = gtk::Label::new(None).create_pango_context().font_map();
    let Some(map) = map else {
        return;
    };
    for file in files {
        if let Err(error) = map.add_font_file(&file) {
            eprintln!("The font {} cannot be used: {error}", file.display());
        }
    }
}
