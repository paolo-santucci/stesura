//! What says that a voice reads, at the bottom of the desk, with the button that stops
//! it (mockup 61).

use std::cell::Cell;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::gdk;

/// From the bottom edge of the window: above the corner labels.
const BOTTOM_MARGIN: i32 = 24;

/// The page passes under the bar, so it is as solid as a popover, with `radius.card`.
const RULES: &str = "
.reading-bar {
  background-color: var(--popover-bg-color);
  color: var(--popover-fg-color);
  box-shadow: 0 0 0 1px var(--shade-color), 0 5px 14px var(--shade-color);
  border-radius: 12px;
}
";

/// Adds the rules to the display, once.
fn install_rules() {
    thread_local! {
        static INSTALLED: Cell<bool> = const { Cell::new(false) };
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

/// The bar on screen. Dropping it takes it away.
pub(super) struct StopBar {
    desk: gtk::Overlay,
    bar: gtk::Box,
}

impl StopBar {
    /// Shows the bar on `desk`; its button calls `stops`.
    pub(super) fn show(desk: &gtk::Overlay, stops: impl Fn() + 'static) -> Self {
        install_rules();
        let label = gtk::Label::builder()
            .label(gettext("Reading aloud"))
            .margin_start(6)
            .margin_end(6)
            .build();
        let content = adw::ButtonContent::builder()
            .icon_name("media-playback-stop-symbolic")
            .label(pgettext("reading aloud", "Stop"))
            .build();
        let button = gtk::Button::builder()
            .child(&content)
            // The author who clicks goes on writing.
            .focus_on_click(false)
            .build();
        button.set_widget_name("stop-reading");
        button.add_css_class("raised");
        button.connect_clicked(move |_| stops());
        let bar = gtk::Box::builder()
            .spacing(6)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::End)
            .margin_bottom(BOTTOM_MARGIN)
            .build();
        bar.add_css_class("toolbar");
        bar.add_css_class("reading-bar");
        bar.append(&label);
        bar.append(&button);
        desk.add_overlay(&bar);
        Self {
            desk: desk.clone(),
            bar,
        }
    }
}

impl Drop for StopBar {
    fn drop(&mut self) {
        self.desk.remove_overlay(&self.bar);
    }
}
