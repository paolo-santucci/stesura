//! The few rules of the bookshelf that no Adwaita style class gives: the shape of a
//! cover, the empty cover of New Book, the space around a tile and a bar no wider than
//! its cover (bible 6.6), and the dark over a cover while the next one is painted.

use gtk::gdk;

/// `radius.small` is 6 px. A tile has 8 px around its cover, for its focus ring.
const RULES: &str = "
.book-tile { padding: 8px; border-radius: 12px; font-weight: inherit; }
.book-tile:drop(active) { box-shadow: inset 3px 0 var(--accent-color); }
.book-cover, .new-book-cover { border-radius: 6px; }
.book-cover { box-shadow: 0 1px 2px var(--shade-color), 0 5px 14px var(--shade-color); }
.awaited-cover { background: color-mix(in srgb, black 55%, transparent); color: white; border-radius: 6px; font-weight: bold; }
/* The edges of the books behind a bound volume (mockup 67). GTK draws the first shadow at
   the bottom, where CSS puts it on top: the farther edge comes first, line and then page. */
.bound .book-cover { box-shadow: 10px 10px 0 0 color-mix(in srgb, var(--view-bg-color) 60%, var(--view-fg-color)), 10px 10px 0 -1px color-mix(in srgb, var(--view-bg-color) 80%, var(--view-fg-color)), 5px 5px 0 0 color-mix(in srgb, var(--view-bg-color) 60%, var(--view-fg-color)), 5px 5px 0 -1px color-mix(in srgb, var(--view-bg-color) 80%, var(--view-fg-color)); }
.book-tile progressbar > trough { min-width: 0; }
.new-book-cover { border: 2px dashed color-mix(in srgb, currentColor 30%, transparent); }
.shelf-heading > button { padding: 4px 8px; }
.library-title .title, .library-title .subtitle { padding: 0 4px; }
.library-title .subtitle { font-weight: normal; }
";

/// Adds the rules to the display, once.
pub(super) fn install() {
    thread_local! {
        static INSTALLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    let Some(display) = gdk::Display::default() else {
        return;
    };
    if INSTALLED.replace(true) {
        return;
    }
    let provider = gtk::CssProvider::new();
    provider.load_from_string(RULES);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
