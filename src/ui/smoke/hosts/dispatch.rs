//! Hosts smoke scenario: the string-addressed dispatch of `BookHosts` over
//! standalone hosts.
//!
//! Items reach their host by slot id; an unknown slot, an item of the wrong
//! kind and a duplicate id are refused with a typed error and change nothing;
//! removing an owner sums what the five hosts removed.

use adw::prelude::*;

use crate::ui::hosts::aid_host::AidHost;
use crate::ui::hosts::margin_host::{MarginHost, MarginSection};
use crate::ui::hosts::menu_host::{MenuEntry, MenuHost};
use crate::ui::hosts::offer_host::OfferHost;
use crate::ui::hosts::page_host::PageHost;
use crate::ui::hosts::slots::{MAIN_MENU, ROW_MENU};
use crate::ui::hosts::status_host::StatusHost;
use crate::ui::hosts::view_host::{ViewHost, ViewItem};
use crate::ui::hosts::{BookHosts, Books, HostError, HostItem, HostsReport, Owner};
use crate::ui::manuscript_view::ManuscriptView;
use crate::ui::page_area::PageArea;

/// The book title the window title shows (author content, not interface text).
const BOOK_TITLE: &str = "Il ponte";
/// The owner of every item this scenario registers.
const FEATURE: Owner = Owner::Feature("dispatch-smoke");

fn hosts() -> BookHosts {
    let header = adw::HeaderBar::new();
    let toolbar = adw::ToolbarView::new();
    let title = adw::WindowTitle::new(BOOK_TITLE, "");
    BookHosts {
        views: ViewHost::new(&header, &toolbar, &title),
        pages: PageHost::new(&PageArea::new(&ManuscriptView::new())),
        margin: MarginHost::new(&gtk::Box::new(gtk::Orientation::Vertical, 0)),
        main_menu: MenuHost::new(MAIN_MENU),
        row_menu: MenuHost::new(ROW_MENU),
        faces: OfferHost::new(),
        sections: OfferHost::new(),
        footnotes: OfferHost::new(),
        formats: OfferHost::new(),
        export_pages: OfferHost::new(),
        looks: OfferHost::new(),
        note_pages: OfferHost::new(),
        aids: AidHost::default(),
        status: StatusHost::default(),
    }
}

fn view(id: &'static str) -> HostItem {
    HostItem::View(ViewItem {
        id,
        owner: FEATURE,
        order: 100,
        title: || "View".to_owned(),
        icon: "view-list-symbolic",
        widget: gtk::Button::new().upcast(),
        focus: None,
        follows_caret: false,
    })
}

fn margin(id: &'static str) -> HostItem {
    HostItem::Margin(MarginSection {
        id,
        owner: FEATURE,
        order: 100,
        heading: || "Heading".to_owned(),
        widget: gtk::Box::new(gtk::Orientation::Vertical, 0).upcast(),
    })
}

fn entry(id: &'static str) -> HostItem {
    HostItem::Menu(MenuEntry {
        id,
        owner: FEATURE,
        order: 100,
        label: || "Entry".to_owned(),
        action: "win.dispatch-smoke",
        target: None,
        accelerator: None,
        hide_when_disabled: false,
        books: Books::Any,
    })
}

/// Asserts that `result` is the refusal `expected` and that the hosts report
/// the same state as before the call.
fn refused(
    hosts: &BookHosts,
    before: &HostsReport,
    result: Result<(), HostError>,
    expected: HostError,
) {
    assert_eq!(result, Err(expected));
    assert_eq!(
        &hosts.describe(),
        before,
        "a refused registration changed a host"
    );
}

/// Runs the scenario. Prints nothing; a failed check panics.
pub(super) fn run() {
    let hosts = hosts();
    assert_eq!(hosts.describe(), HostsReport::default());

    hosts
        .register("view", view("dispatch-view"))
        .expect("a view reaches the view host");
    hosts
        .register("margin", margin("dispatch-margin"))
        .expect("a section reaches the MARGIN host");
    hosts
        .register("main-menu.output", entry("dispatch-output"))
        .expect("an entry reaches a main menu section");
    hosts
        .register("row-menu.export", entry("dispatch-export"))
        .expect("an entry reaches a row menu group");
    let report = hosts.describe();
    assert_eq!(report.views, ["dispatch-view"]);
    assert_eq!(report.margin, ["dispatch-margin"]);
    assert_eq!(report.main_menu, [("output", vec!["dispatch-output"])]);
    assert_eq!(report.row_menu, [("export", vec!["dispatch-export"])]);

    for slot in [
        "no-such-host",
        "main-menu.no-such",
        "row-menu",
        "row-menu.",
        "",
    ] {
        let result = hosts.register(slot, entry("dispatch-unknown"));
        refused(
            &hosts,
            &report,
            result,
            HostError::UnknownSlot(slot.to_owned()),
        );
    }
    let result = hosts.register("row-menu.edit", view("dispatch-wrong"));
    refused(
        &hosts,
        &report,
        result,
        HostError::WrongKind {
            slot: "row-menu.edit".to_owned(),
        },
    );
    let result = hosts.register("view", margin("dispatch-wrong"));
    refused(
        &hosts,
        &report,
        result,
        HostError::WrongKind {
            slot: "view".to_owned(),
        },
    );
    let result = hosts.register("margin", entry("dispatch-wrong"));
    refused(
        &hosts,
        &report,
        result,
        HostError::WrongKind {
            slot: "margin".to_owned(),
        },
    );
    let result = hosts.register("view", view("dispatch-view"));
    refused(
        &hosts,
        &report,
        result,
        HostError::DuplicateId("dispatch-view"),
    );
    let result = hosts.register("margin", margin("dispatch-margin"));
    refused(
        &hosts,
        &report,
        result,
        HostError::DuplicateId("dispatch-margin"),
    );
    let result = hosts.register("main-menu.output", entry("dispatch-output"));
    refused(
        &hosts,
        &report,
        result,
        HostError::DuplicateId("dispatch-output"),
    );

    assert_eq!(hosts.remove_owner(Owner::Feature("other")), 0);
    assert_eq!(hosts.remove_owner(FEATURE), 4);
    assert_eq!(hosts.remove_owner(FEATURE), 0);
    assert_eq!(hosts.describe(), HostsReport::default());
}
