//! The small window for what stands between the start and the library: it is opening,
//! or it is not there.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::glib;

/// A disk that answers sooner needs no word (HIG, spinners).
const PATIENCE: Duration = Duration::from_millis(700);

/// A window with one message, or the promise of one.
pub(super) struct Notice {
    window: adw::ApplicationWindow,
    closed: Rc<Cell<bool>>,
}

impl Notice {
    fn new(app: &adw::Application, page: &adw::StatusPage) -> Self {
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::builder().show_title(false).build());
        view.set_content(Some(page));
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Stesura")
            .default_width(560)
            .default_height(460)
            .content(&view)
            .build();
        Self {
            window,
            closed: Rc::default(),
        }
    }

    /// A notice that the library is opening, shown when it is not closed soon.
    pub(super) fn after_a_while(app: &adw::Application) -> Self {
        let page = adw::StatusPage::builder()
            .title(gettext("Opening Your Library…"))
            .build();
        page.set_paintable(Some(&adw::SpinnerPaintable::new(Some(&page))));
        let notice = Self::new(app, &page);
        let (window, closed) = (notice.window.downgrade(), Rc::clone(&notice.closed));
        glib::timeout_add_local_once(PATIENCE, move || {
            if let Some(window) = window.upgrade().filter(|_| !closed.get()) {
                window.present();
            }
        });
        notice
    }

    pub(super) fn window(&self) -> &gtk::Window {
        self.window.upcast_ref()
    }

    pub(super) fn close(&self) {
        self.closed.set(true);
        // `destroy`, because a window that was never shown does not close.
        self.window.destroy();
    }
}

/// Says that the library cannot be opened and why, with a way to try again and one to
/// choose another folder.
pub(super) fn not_available(
    app: &adw::Application,
    reason: &str,
    try_again: impl Fn() + 'static,
    choose: impl Fn(&gtk::Window) + 'static,
) {
    let page = adw::StatusPage::builder()
        .icon_name("folder-symbolic")
        .title(gettext("Library Not Available"))
        .description(glib::markup_escape_text(reason))
        .build();
    let again = button(&pgettext("start", "Try Again"), "try-again");
    again.add_css_class("suggested-action");
    let other = button(&gettext("Choose Folder…"), "choose-folder");
    let buttons = gtk::Box::new(gtk::Orientation::Vertical, 12);
    buttons.set_halign(gtk::Align::Center);
    buttons.append(&again);
    buttons.append(&other);
    page.set_child(Some(&buttons));
    let notice = Rc::new(Notice::new(app, &page));
    let shown = Rc::clone(&notice);
    again.connect_clicked(move |_| {
        // First, so that the application always has a window or a hold.
        try_again();
        shown.close();
    });
    let shown = Rc::clone(&notice);
    other.connect_clicked(move |_| choose(shown.window()));
    notice.window.present();
    again.grab_focus();
}

fn button(label: &str, name: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.set_widget_name(name);
    button.add_css_class("pill");
    button
}
