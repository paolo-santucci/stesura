//! The fixture module: the contribution of the test-only `fixture` feature to
//! the hosts of a book window.
//!
//! It registers one view, one MARGIN section, one main-menu entry and one
//! row-menu entry, each through `BookHosts::register` with the owner
//! `Feature("fixture")`, so that turning the feature off is one
//! `remove_owner` call. It names slots as strings and touches no host source,
//! which is what the smoke and `tests/test_shell_hosts.py` check (FR-33).
//!
//! The labels are the item ids, not interface text: the module exists only in
//! the fixture build, which no author ever runs.

use gtk::prelude::*;

use super::feature_modules::ModuleUi;
use super::hosts::margin_host::MarginSection;
use super::hosts::menu_host::MenuEntry;
use super::hosts::slots::{order_of, MARGIN_ORDER};
use super::hosts::view_host::ViewItem;
use super::hosts::{BookHosts, Books, HostError, HostItem, Owner};

/// The registry id of the feature and the owner of every item below.
const FEATURE_ID: &str = "fixture";
const OWNER: Owner = Owner::Feature(FEATURE_ID);
/// The accessible names of the test controls (they never reach a user).
const VIEW_NAME: &str = "fixture-view";
const MARGIN_NAME: &str = "fixture-margin";

/// The order of the test view: after the Manuscript view, before any later one.
const VIEW_ORDER: u32 = 20;

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

/// Registers the four contributions. The first refusal ends the call; the
/// caller then removes whatever was already registered by owner.
fn install(hosts: &BookHosts) -> Result<(), HostError> {
    // Test-only controls: the tooltip is their accessible name (NFR-01).
    let view = gtk::Button::new();
    view.set_tooltip_text(Some(VIEW_NAME));
    hosts.register(
        "view",
        HostItem::View(ViewItem {
            id: "fixture-view",
            owner: OWNER,
            order: VIEW_ORDER,
            title: || "fixture-view".to_owned(),
            icon: "view-list-symbolic",
            widget: view.clone().upcast(),
            focus: Some(view.upcast()),
            follows_caret: false,
        }),
    )?;
    let section = gtk::Button::new();
    section.set_tooltip_text(Some(MARGIN_NAME));
    hosts.register(
        "margin",
        HostItem::Margin(MarginSection {
            id: "fixture-margin",
            owner: OWNER,
            order: order_of(MARGIN_ORDER, "fixture-margin"),
            heading: || "fixture-margin".to_owned(),
            widget: section.upcast(),
        }),
    )?;
    hosts.register(
        "main-menu.output",
        HostItem::Menu(MenuEntry {
            id: "fixture-output",
            owner: OWNER,
            order: 100,
            label: || "fixture-output".to_owned(),
            action: "win.fixture-first",
            target: None,
            accelerator: None,
            hide_when_disabled: false,
            books: Books::Any,
        }),
    )?;
    hosts.register(
        "row-menu.export",
        HostItem::Menu(MenuEntry {
            id: "fixture-export",
            owner: OWNER,
            order: 100,
            label: || "fixture-export".to_owned(),
            action: "win.fixture-second",
            target: None,
            accelerator: None,
            hide_when_disabled: false,
            books: Books::Any,
        }),
    )
}
