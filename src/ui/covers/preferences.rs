//! The group Painted Covers of the General page: removing the key (COV-04, mockup 62).

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::glib;

use super::outside;
use crate::ui::window::Workspace;

/// The group, which shows itself once a key was found: without one there is nothing to
/// remove, and the dialog that needs a key asks for it.
pub(super) fn group(state: &Rc<Workspace>) -> adw::PreferencesGroup {
    let remove = gtk::Button::builder()
        .label(gettext("Remove Key"))
        .valign(gtk::Align::Center)
        .build();
    let row = adw::ActionRow::builder()
        .title(gettext("OpenAI Key"))
        .subtitle(gettext(
            "In the keyring of this computer, never in the library",
        ))
        .build();
    row.add_suffix(&remove);
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Painted Covers"))
        .visible(false)
        .build();
    group.set_widget_name("painted-covers");
    group.add(&row);

    let weak = group.downgrade();
    glib::spawn_future_local(async move {
        let has_key = outside().keys.key().await.is_some();
        if let Some(group) = weak.upgrade() {
            group.set_visible(has_key);
        }
    });
    let (weak, state) = (group.downgrade(), Rc::downgrade(state));
    remove.connect_clicked(move |_| {
        let (weak, state) = (weak.clone(), state.clone());
        glib::spawn_future_local(async move {
            let is_gone = outside().keys.forget().await;
            if let Some(group) = weak.upgrade() {
                group.set_visible(!is_gone);
            }
            if let Some(state) = state.upgrade() {
                state.tell(&if is_gone {
                    gettext("Key removed")
                } else {
                    gettext("The keyring did not remove the key")
                });
            }
        });
    });
    group
}
