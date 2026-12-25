//! Hosts smoke scenario: the MARGIN host on a standalone MARGIN pane.
//!
//! A pane with no section shows only its header; sections registered by id
//! appear in canonical order under their headings; removing a module's
//! sections takes the container away again, leaving no gap.

use crate::ui::hosts::margin_host::MarginSection;
use crate::ui::hosts::{HostError, Owner};
use crate::ui::margin_pane::MarginPane;
use gtk::prelude::*;

const FEATURE: Owner = Owner::Feature("margin-smoke");

fn cards_heading() -> String {
    String::from("cards-heading")
}

fn placeholders_heading() -> String {
    String::from("placeholders-heading")
}

fn darlings_heading() -> String {
    String::from("darlings-heading")
}

fn notes_link_heading() -> String {
    String::from("notes-link-heading")
}

fn unknown_heading() -> String {
    String::from("unknown-heading")
}

fn section(id: &'static str, heading: fn() -> String) -> MarginSection {
    MarginSection {
        id,
        owner: FEATURE,
        order: crate::ui::hosts::slots::order_of(crate::ui::hosts::slots::MARGIN_ORDER, id),
        heading,
        widget: gtk::Box::new(gtk::Orientation::Vertical, 0).upcast(),
    }
}

/// Every descendant of `widget`, depth first.
fn descendants(widget: &gtk::Widget, found: &mut Vec<gtk::Widget>) {
    let mut child = widget.first_child();
    while let Some(current) = child {
        found.push(current.clone());
        descendants(&current, found);
        child = current.next_sibling();
    }
}

/// The text of every heading label under `widget`, in tree order; asserts that
/// each one carries the `caption-heading` style class.
fn heading_texts(widget: &gtk::Widget) -> Vec<String> {
    let mut all = Vec::new();
    descendants(widget, &mut all);
    all.iter()
        .filter_map(|found| found.downcast_ref::<gtk::Label>())
        .filter(|label| label.label().ends_with("-heading"))
        .map(|label| {
            assert!(
                label.has_css_class("caption-heading"),
                "heading {} lacks caption-heading",
                label.label()
            );
            label.label().to_string()
        })
        .collect()
}

pub(super) fn run() {
    let pane = MarginPane::new();
    pane.refresh(1, "Arrival", 3);
    let host = pane.host();
    let container = host.widget();

    // No section: the header shows, the container does not, and nothing of a
    // section exists in the tree.
    assert!(pane.widget().is_visible());
    assert!(
        !container.get_visible(),
        "empty MARGIN container is visible"
    );
    assert!(
        container.first_child().is_none(),
        "empty container has children"
    );
    let mut all = Vec::new();
    descendants(pane.widget(), &mut all);
    assert!(
        all.iter().all(|found| !found.is::<gtk::ListBox>()),
        "a placeholder list box exists with no section"
    );
    assert!(heading_texts(pane.widget()).is_empty());

    // Registration order differs from canonical order; the unknown id is last.
    host.add(section("placeholders", placeholders_heading))
        .unwrap();
    host.add(section("cards", cards_heading)).unwrap();
    host.add(section("unknown-x", unknown_heading)).unwrap();
    host.add(section("notes-link", notes_link_heading)).unwrap();
    host.add(section("darlings", darlings_heading)).unwrap();
    assert!(container.get_visible());
    assert_eq!(
        host.ids(),
        [
            "cards",
            "placeholders",
            "darlings",
            "notes-link",
            "unknown-x"
        ]
    );
    assert_eq!(
        heading_texts(container.upcast_ref()),
        [
            "cards-heading",
            "placeholders-heading",
            "darlings-heading",
            "notes-link-heading",
            "unknown-heading"
        ]
    );

    // A duplicate id is refused and changes nothing.
    assert_eq!(
        host.add(section("cards", cards_heading)),
        Err(HostError::DuplicateId("cards"))
    );
    assert_eq!(host.ids().len(), 5);
    assert_eq!(heading_texts(container.upcast_ref()).len(), 5);

    // Removing the owner removes every section, hides the container and
    // leaves no gap; a second removal finds nothing.
    assert_eq!(host.remove_owner(FEATURE), 5);
    assert!(host.ids().is_empty());
    assert!(!container.get_visible());
    assert!(container.first_child().is_none());
    assert_eq!(container.measure(gtk::Orientation::Vertical, -1).0, 0);
    assert_eq!(host.remove_owner(FEATURE), 0);
}
