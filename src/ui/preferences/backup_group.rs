//! The Backups group of the General page: where the backups go and when the last one
//! was made (STO-06).

use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};

use crate::ui::backups::Backups;
use crate::ui::{cut_date, error_text};

/// Builds the group from the settings of `backups`.
pub(in crate::ui) fn backup_group(
    backups: &Rc<Backups>,
    show_toast: &Rc<dyn Fn(&adw::Toast)>,
) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(gettext("Backups"))
        .description(gettext(
            "Stesura makes a copy of the library every day and keeps the last 14. A copy on the same disk is lost with that disk, so a folder on another one is safer.",
        ))
        .build();
    let folder = adw::ActionRow::builder()
        .title(gettext("Backup Folder"))
        .use_markup(false)
        .build();
    let reset = gtk::Button::builder()
        .icon_name("edit-undo-symbolic")
        .tooltip_text(gettext("Use the Library Folder"))
        .valign(gtk::Align::Center)
        .build();
    reset.update_property(&[gtk::accessible::Property::Label(&gettext(
        "Use the Library Folder",
    ))]);
    reset.add_css_class("flat");
    let choose = gtk::Button::builder()
        .label(gettext("Choose…"))
        .valign(gtk::Align::Center)
        .build();
    folder.add_suffix(&reset);
    folder.add_suffix(&choose);
    let last = adw::ActionRow::builder()
        .title(gettext("Last Backup"))
        .use_markup(false)
        .build();
    group.add(&folder);
    group.add(&last);

    let refresh: Rc<dyn Fn()> = {
        let backups = Rc::downgrade(backups);
        let (folder, last, reset) = (folder.downgrade(), last.downgrade(), reset.downgrade());
        Rc::new(move || {
            let (Some(backups), Some(folder), Some(last), Some(reset)) = (
                backups.upgrade(),
                folder.upgrade(),
                last.upgrade(),
                reset.upgrade(),
            ) else {
                return;
            };
            let chosen = backups.folder();
            // The button that is about to go must not take the focus with it.
            if chosen.is_none() && reset.has_focus() {
                folder.child_focus(gtk::DirectionType::TabForward);
            }
            reset.set_visible(chosen.is_some());
            folder.set_subtitle(&match chosen {
                Some(chosen) => chosen.display().to_string(),
                None => gettext("In the library folder"),
            });
            glib::spawn_future_local(async move {
                last.set_subtitle(&match backups.last().await {
                    Ok(Some(day)) => cut_date::in_words(day, cut_date::today()),
                    Ok(None) => gettext("None yet"),
                    Err(error) => error_text::message(&error),
                });
            });
        })
    };
    refresh();
    backups.on_finished({
        let refresh = Rc::clone(&refresh);
        move || refresh()
    });

    let set = {
        let (backups, show_toast) = (Rc::downgrade(backups), Rc::clone(show_toast));
        Rc::new(move |chosen| {
            let Some(backups) = backups.upgrade() else {
                return;
            };
            if let Err(error) = backups.set_folder(chosen) {
                let toast = adw::Toast::builder()
                    .title(error_text::message(&error))
                    .use_markup(false)
                    .build();
                show_toast(&toast);
            }
            refresh();
        })
    };
    reset.connect_clicked({
        let set = Rc::clone(&set);
        move |_| set(None)
    });
    choose.connect_clicked(move |button| {
        let dialog = gtk::FileDialog::builder()
            .title(gettext("Choose the Backup Folder"))
            .accept_label(gettext("Choose"))
            .modal(true)
            .build();
        let window = button.root().and_downcast::<gtk::Window>();
        let set = Rc::clone(&set);
        dialog.select_folder(window.as_ref(), gio::Cancellable::NONE, move |result| {
            if let Some(folder) = result.ok().and_then(|file| file.path()) {
                set(Some(folder));
            }
        });
    });
    group
}
