//! Brighter Interface in the chrome (UX-06, bible 4.5): secondary text at full
//! strength. The page has its own part of it, in `page_theme`.
//!
//! libadwaita draws every secondary label with the opacity `--dim-opacity`, so the
//! two settings are two values of it: one for the window, one for the side panes.

use std::cell::RefCell;

use gtk::gdk;
use stesura_core::page_look::PageLook;

use super::look;

/// The class of the two side panes, where the outline, the notes and the Darlings
/// are.
pub(super) const PANE_CLASS: &str = "side-pane";
/// `--dim-opacity` of libadwaita, for a pane that is not brighter in a window that
/// is, and the same with high contrast.
const DIM: &str = "55%";
const DIM_HIGH_CONTRAST: &str = "90%";

/// The rules for `look`; empty when the system's own are right.
fn rules(look: &PageLook, high_contrast: bool) -> String {
    let dim = if high_contrast {
        DIM_HIGH_CONTRAST
    } else {
        DIM
    };
    let mut css = String::new();
    if look.brighter_writing {
        css.push_str(":root {\n  --dim-opacity: 100%;\n}\n");
    }
    if look.brighter_writing != look.brighter_panes {
        let opacity = if look.brighter_panes { "100%" } else { dim };
        css.push_str(&format!(
            ".{PANE_CLASS} {{\n  --dim-opacity: {opacity};\n}}\n"
        ));
    }
    css
}

thread_local! {
    /// The one provider of these rules for the display.
    static PROVIDER: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

/// Loads the rules for the look in use and again after each change of it or of the
/// contrast, for as long as `window` lives.
pub(super) fn follow(window: &adw::ApplicationWindow) {
    install(&look::current().device);
    look::connect_changed(window, |_| install(&look::current().device));
    adw::StyleManager::default().connect_high_contrast_notify(|_| install(&look::current().device));
}

/// Loads the rules for `look`, in place of those loaded before. Does nothing without
/// a display.
fn install(look: &PageLook) {
    let css = rules(look, adw::StyleManager::default().is_high_contrast());
    PROVIDER.with_borrow_mut(|slot| {
        if let Some(provider) = slot {
            provider.load_from_string(&css);
            return;
        }
        let Some(display) = gdk::Display::default() else {
            return;
        };
        let provider = gtk::CssProvider::new();
        provider.load_from_string(&css);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        *slot = Some(provider);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn css(brighter_writing: bool, brighter_panes: bool) -> String {
        let look = PageLook {
            brighter_writing,
            brighter_panes,
            ..PageLook::default()
        };
        rules(&look, false)
    }

    #[test]
    fn each_setting_changes_its_own_part_of_the_window() {
        assert_eq!(css(false, false), "");
        assert_eq!(
            css(false, true),
            ".side-pane {\n  --dim-opacity: 100%;\n}\n"
        );
        assert_eq!(css(true, true), ":root {\n  --dim-opacity: 100%;\n}\n");
        assert!(css(true, false).ends_with(".side-pane {\n  --dim-opacity: 55%;\n}\n"));
    }

    #[test]
    fn a_pane_that_is_not_brighter_keeps_the_strength_of_high_contrast() {
        let look = PageLook {
            brighter_writing: true,
            brighter_panes: false,
            ..PageLook::default()
        };
        assert!(rules(&look, true).contains("--dim-opacity: 90%"));
    }
}
