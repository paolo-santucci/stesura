//! The primary menu button of the project window header. Its model is the
//! main-menu host, whose sections the shell and the feature modules fill.

use adw::prelude::*;
use gettextrs::gettext;

use super::super::hosts::menu_host::MenuHost;
use super::super::hosts::slots::MAIN_MENU;

/// The widget name the smoke finds the button by.
const BUTTON_NAME: &str = "main-menu";

/// The main menu button and the host behind it. Cloning shares the widgets.
#[derive(Clone)]
pub(super) struct MainMenu {
    button: gtk::MenuButton,
    host: MenuHost,
}

impl MainMenu {
    pub(super) fn new() -> Self {
        let host = MenuHost::new(MAIN_MENU);
        let button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(host.model())
            .primary(true)
            .tooltip_text(gettext("Main menu"))
            .build();
        button.set_widget_name(BUTTON_NAME);
        button.update_property(&[gtk::accessible::Property::Label(&gettext("Main menu"))]);
        MainMenu { button, host }
    }

    /// The header button that opens the menu.
    pub(super) fn button(&self) -> &gtk::MenuButton {
        &self.button
    }

    /// The host that owns the sections of the menu.
    pub(super) fn host(&self) -> &MenuHost {
        &self.host
    }
}
