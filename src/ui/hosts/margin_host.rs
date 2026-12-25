//! The MARGIN host: the ordered sections of the margin pane, below its header.
//!
//! A section is a heading and a widget that a module registers by id and
//! order. The shell offers the slot; the sections themselves (cards,
//! placeholders, darlings, the notes link) arrive with later milestones. While
//! no section is registered the container is hidden, so the pane shows only its
//! header and no empty list stands in for a feature that does not exist
//! (FR-09, HD-06).
//!
//! A registration lives as long as the [`MarginHost`], which a
//! [`MarginPane`](crate::ui::margin_pane::MarginPane) owns: one book window
//! (HD-02). Leaving the book drops the pane and every section with it; a module
//! that turns itself off earlier calls [`MarginHost::remove_owner`].

use super::ordered::{Keyed, Ordered};
use super::{HostError, Owner};
use crate::ui::style;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Space before a section without a heading, that of a heading (bible 6.3: 18 px top).
const HEADING_TOP: i32 = 18;
/// Space at the sides of the body of a section (bible 6.3: 12 px).
const SECTION_START: i32 = 12;

/// One section of the MARGIN pane.
pub(in crate::ui) struct MarginSection {
    /// The section id, unique in the host; ids in `MARGIN_ORDER` take their
    /// canonical place, any other id goes last in registration order.
    pub(in crate::ui) id: &'static str,
    /// Who registered the section.
    pub(in crate::ui) owner: Owner,
    /// The canonical order; lower comes first. Take it
    /// from `order_of(MARGIN_ORDER, id)` for a listed id.
    pub(in crate::ui) order: u32,
    /// The visible heading, translated when called; empty for none.
    pub(in crate::ui) heading: fn() -> String,
    /// The section body. While it is not visible the heading is hidden too.
    pub(in crate::ui) widget: gtk::Widget,
}

/// What the host keeps of a registered section: its key and the box that holds
/// the heading and the body, so that removal takes both out together.
struct Entry {
    id: &'static str,
    owner: Owner,
    order: u32,
    root: gtk::Box,
}

impl Keyed for Entry {
    fn id(&self) -> &'static str {
        self.id
    }
    fn owner(&self) -> Owner {
        self.owner
    }
    fn order(&self) -> u32 {
        self.order
    }
}

/// The ordered section list of one MARGIN pane. Cloning shares the same list.
#[derive(Clone)]
pub(in crate::ui) struct MarginHost {
    container: gtk::Box,
    entries: Rc<RefCell<Ordered<Entry>>>,
}

impl MarginHost {
    /// Hosts sections in `container`, which is hidden until a section exists.
    pub(in crate::ui) fn new(container: &gtk::Box) -> Self {
        container.set_visible(false);
        Self {
            container: container.clone(),
            entries: Rc::new(RefCell::new(Ordered::new())),
        }
    }

    /// The container the sections live in.
    pub(in crate::ui) fn widget(&self) -> &gtk::Box {
        &self.container
    }

    /// Registers `section` at its canonical place and shows the container.
    ///
    /// # Errors
    ///
    /// `HostError::DuplicateId` when a section with that id exists, whatever
    /// its owner; nothing changes.
    pub(in crate::ui) fn add(&self, section: MarginSection) -> Result<(), HostError> {
        let heading = style::pane_heading(&(section.heading)());
        section.widget.set_margin_start(SECTION_START);
        section.widget.set_margin_end(SECTION_START);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        // A section that is one control needs no heading over it.
        heading.set_visible(!heading.label().is_empty());
        if !heading.is_visible() {
            section.widget.set_margin_top(HEADING_TOP);
        }
        // A section with nothing to show takes its heading away with it.
        section
            .widget
            .bind_property("visible", &root, "visible")
            .sync_create()
            .build();
        root.append(&heading);
        root.append(&section.widget);

        let mut entries = self.entries.borrow_mut();
        let position = entries.insert(Entry {
            id: section.id,
            owner: section.owner,
            order: section.order,
            root: root.clone(),
        })?;
        // The section before the new one in canonical order is its previous
        // sibling in the container, because the two lists are kept in step.
        let previous = position
            .checked_sub(1)
            .and_then(|index| entries.iter().nth(index))
            .map(|entry| entry.root.clone());
        drop(entries);
        self.container.insert_child_after(&root, previous.as_ref());
        self.container.set_visible(true);
        Ok(())
    }

    /// Removes every section of `owner`, hides the container when none is
    /// left, and returns how many were removed.
    pub(in crate::ui) fn remove_owner(&self, owner: Owner) -> usize {
        let removed = self.entries.borrow_mut().remove_owner(owner);
        for entry in &removed {
            self.container.remove(&entry.root);
        }
        self.container
            .set_visible(!self.entries.borrow().is_empty());
        removed.len()
    }

    /// The ids of the registered sections, in displayed order.
    pub(in crate::ui) fn ids(&self) -> Vec<&'static str> {
        self.entries.borrow().iter().map(Keyed::id).collect()
    }
}
