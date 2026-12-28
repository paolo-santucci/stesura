//! The rules of style of Preferences that libadwaita has no class for.

use std::sync::Once;

/// The entry that starts a group has the line in a border of its own over it, outside the
/// background that shows the pointer.
const STYLE: &str = "popover listview row.group-start {
  border-top: 13px solid transparent;
  border-image: linear-gradient(to bottom, transparent 6px, var(--border-color) 6px,
    var(--border-color) 7px, transparent 7px) 13 0 0 0 / 13px 0 0 0;
  border-radius: 6px 6px 6px 6px / 19px 19px 6px 6px;
  background-clip: padding-box;
}";

static STYLED: Once = Once::new();

/// Gives the rules to the display, once.
pub(super) fn install() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    STYLED.call_once(|| {
        let provider = gtk::CssProvider::new();
        provider.load_from_string(STYLE);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
}
