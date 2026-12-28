//! Hosts smoke scenario: the page host, with a second manuscript view as the
//! layout of a module.
//!
//! The action exists only while a module offers a layout; choosing one keeps the
//! caret and gives each layout its own zoom; removing the owner of the layout on
//! screen brings the continuous view back.

use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;

use crate::ui::hosts::ordered::Keyed;
use crate::ui::hosts::page_host::{PageHost, PageItem, PageText, CONTINUOUS};
use crate::ui::hosts::{HostError, Owner};
use crate::ui::manuscript_view::ManuscriptView;
use crate::ui::page_area::PageArea;
use crate::ui::page_surface::PageSurface;

const OWNER: Owner = Owner::Feature("pages-smoke");
const LAYOUT: &str = "pages-smoke";
const ACTION: &str = "page-layout";
/// Synthetic author text.
const TEXT: &str = "one two three";

/// A second view of the same text, in a scroller of its own.
fn second_view(text: &PageText) -> Rc<dyn PageSurface> {
    let view = ManuscriptView::new();
    view.set_buffer(Some(&text.buffer));
    let _scroller = gtk::ScrolledWindow::builder().child(&view).build();
    Rc::new(view)
}

fn item(id: &'static str) -> PageItem {
    PageItem {
        id,
        owner: OWNER,
        order: 100,
        for_scripts: false,
        build: second_view,
    }
}

fn text(view: &ManuscriptView, area: &PageArea) -> PageText {
    PageText {
        buffer: view.buffer(),
        language: "it-IT".to_owned(),
        is_script: false,
        book: Rc::new(|| None),
        copy: Rc::new(|_| false),
        paste: Rc::new(|_| ()),
        paste_as: Rc::new(|_, _| {}),
        rename: Rc::new(|_, _| ()),
        dismiss_sketch: Rc::new(|_| ()),
        menu: gio::Menu::new(),
        area: area.downgrade(),
    }
}

/// Runs the scenario. Prints nothing; a failed check panics.
pub(super) fn run() {
    let app = gtk::gio::Application::default().and_downcast::<gtk::Application>();
    let window = gtk::ApplicationWindow::builder().build();
    window.set_application(app.as_ref());
    let view = ManuscriptView::new();
    let area = PageArea::new(&view);
    window.set_child(Some(&area));
    let host = PageHost::new(&area);
    host.install_action(&window);
    assert!(
        window.lookup_action(ACTION).is_none(),
        "one layout is no choice"
    );

    assert_eq!(
        host.add(item(CONTINUOUS)),
        Err(HostError::DuplicateId(CONTINUOUS)),
        "the id of the shell's layout is taken"
    );
    host.add(item(LAYOUT)).expect("the layout joins the host");
    assert_eq!(item(LAYOUT).id(), LAYOUT);
    assert_eq!(host.ids(), [LAYOUT]);
    let action = window.lookup_action(ACTION).expect("there is a choice");
    host.show(LAYOUT);
    assert_eq!(host.shown(), CONTINUOUS, "no book is connected yet");

    let shown = Rc::new(std::cell::Cell::new(0));
    let count = shown.clone();
    area.connect_shown(move || count.set(count.get() + 1));
    host.set_text(text(&view, &area));
    view.buffer().set_text(TEXT);
    view.buffer().place_cursor(&view.buffer().iter_at_offset(4));
    area.surface().set_zoom(1.5);
    action.activate(Some(&LAYOUT.to_variant()));
    assert_eq!(host.shown(), LAYOUT);
    assert_eq!(action.state(), Some(LAYOUT.to_variant()));
    assert_ne!(area.surface().text(), view.clone().upcast::<gtk::Widget>());
    assert_eq!(
        area.surface().zoom(),
        1.0,
        "a layout starts at its own zoom"
    );
    assert_eq!(view.buffer().cursor_position(), 4, "the caret stays");
    area.surface().set_zoom(0.8);

    action.activate(Some(&"no-such-layout".to_variant()));
    assert_eq!(host.shown(), LAYOUT, "an unknown layout changes nothing");
    action.activate(Some(&CONTINUOUS.to_variant()));
    assert_eq!(area.surface().text(), view.clone().upcast::<gtk::Widget>());
    assert_eq!(area.surface().zoom(), 1.5);
    host.show(LAYOUT);
    assert_eq!(area.surface().zoom(), 0.8, "each layout keeps its zoom");

    assert_eq!(host.remove_owner(OWNER), 1);
    assert_eq!(host.shown(), CONTINUOUS);
    assert_eq!(action.state(), Some(CONTINUOUS.to_variant()));
    assert!(window.lookup_action(ACTION).is_none(), "the choice is gone");
    assert_eq!(shown.get(), 4, "every change was told once");
    host.uninstall_action();
    window.destroy();
}
