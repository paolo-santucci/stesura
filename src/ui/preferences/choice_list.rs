//! The list of a row that chooses, with its entries in groups: a line between two groups
//! and a second line of text under an entry that needs one (mockups 59 and 63).
//!
//! It knows no setting. The row stores what the author chose.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use super::style;

/// The class of an entry that starts a group, and of its row in the list.
const GROUP_START: &str = "group-start";

/// One entry of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ListEntry {
    pub(in crate::ui) name: String,
    /// What stands under the name, if anything.
    pub(in crate::ui) note: Option<String>,
}

/// The list of one [`adw::ComboRow`]. Cloning shares it.
#[derive(Clone)]
pub(in crate::ui) struct ChoiceList {
    row: glib::WeakRef<adw::ComboRow>,
    /// The entries of every group, in the order of the list.
    groups: Rc<RefCell<Vec<Vec<ListEntry>>>>,
}

impl ChoiceList {
    /// Gives `row` an empty list.
    pub(in crate::ui) fn on(row: &adw::ComboRow) -> Self {
        style::install();
        let groups = Rc::new(RefCell::new(Vec::new()));
        row.set_expression(Some(gtk::PropertyExpression::new(
            gtk::StringObject::static_type(),
            gtk::Expression::NONE,
            "string",
        )));
        row.set_list_factory(Some(&entry_factory(row, &groups)));
        Self {
            row: row.downgrade(),
            groups,
        }
    }

    /// Shows `groups`. The row then has its first entry selected.
    pub(in crate::ui) fn show(&self, groups: &[Vec<ListEntry>]) {
        // The rows read their entries as soon as the model changes.
        self.groups.replace(groups.to_vec());
        let entries = groups.iter().flatten();
        let names: Vec<&str> = entries.map(|entry| entry.name.as_str()).collect();
        if let Some(row) = self.row.upgrade() {
            row.set_model(Some(&gtk::StringList::new(&names)));
        }
    }
}

/// The parts of an entry on screen.
struct EntryFace {
    name: gtk::Label,
    note: gtk::Label,
    check: gtk::Image,
}

impl EntryFace {
    /// The parts of the entry `factory` made for `item`.
    fn of(item: &gtk::ListItem) -> Option<Self> {
        let face = item.child()?;
        let words = face.first_child()?;
        let name = words.first_child()?;
        Some(Self {
            note: name.next_sibling()?.downcast().ok()?,
            name: name.downcast().ok()?,
            check: words.next_sibling()?.downcast().ok()?,
        })
    }
}

/// Draws an entry: its name, its note, and a mark on the chosen one.
fn entry_factory(
    row: &adw::ComboRow,
    groups: &Rc<RefCell<Vec<Vec<ListEntry>>>>,
) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    let weak = row.downgrade();
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let label = || {
            gtk::Label::builder()
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build()
        };
        let (name, note) = (label(), label());
        name.set_max_width_chars(32);
        note.add_css_class("caption");
        note.add_css_class("dim-label");
        let words = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .hexpand(true)
            .build();
        words.append(&name);
        words.append(&note);
        let face = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        face.append(&words);
        face.append(&gtk::Image::from_icon_name("object-select-symbolic"));
        face.connect_map(|face| mark_row(face.upcast_ref()));
        item.set_child(Some(&face));
        if let Some(row) = weak.upgrade() {
            // Ends with the item, which the list makes and drops as it likes.
            row.connect_closure(
                "notify::selected-item",
                false,
                glib::closure_local!(
                    #[watch]
                    item,
                    move |row: &adw::ComboRow, _: &glib::ParamSpec| mark_chosen(row, item)
                ),
            );
        }
    });
    let (weak, groups) = (row.downgrade(), Rc::clone(groups));
    factory.connect_bind(move |_, item| {
        let (Some(item), Some(row)) = (item.downcast_ref::<gtk::ListItem>(), weak.upgrade()) else {
            return;
        };
        let Some(face) = EntryFace::of(item) else {
            return;
        };
        let groups = groups.borrow();
        // A search shows a part of the list, so the entry is found by its name.
        let shown = item.item().and_downcast::<gtk::StringObject>();
        let shown = shown.map(|shown| shown.string());
        let is_shown = |entry: &ListEntry| Some(entry.name.as_str()) == shown.as_deref();
        let entry = groups.iter().flatten().find(|entry| is_shown(entry));
        let starts = |group: &Vec<ListEntry>| group.first().is_some_and(is_shown);
        let starts_group = item.position() > 0 && groups.iter().any(starts);
        if let Some(face) = item.child() {
            if starts_group {
                face.add_css_class(GROUP_START);
            } else {
                face.remove_css_class(GROUP_START);
            }
            mark_row(&face);
        }
        face.name.set_label(entry.map_or("", |entry| &entry.name));
        let note = entry.and_then(|entry| entry.note.as_deref());
        face.note.set_label(note.unwrap_or(""));
        face.note.set_visible(note.is_some());
        mark_chosen(&row, item);
    });
    factory
}

/// Gives the row around `face` the line over a group, or takes it away.
///
/// GTK binds an entry before its row has an owner. The Rust binding takes ownership of
/// such a widget when it is asked for, and frees it afterwards, which crashes GTK. So the
/// row is only touched while it is on screen.
fn mark_row(face: &gtk::Widget) {
    if !face.is_mapped() {
        return;
    }
    let Some(row) = face.parent() else {
        return;
    };
    if face.has_css_class(GROUP_START) {
        row.add_css_class(GROUP_START);
    } else {
        row.remove_css_class(GROUP_START);
    }
}

/// Shows the mark of the entry in `item` when `row` has it chosen.
fn mark_chosen(row: &adw::ComboRow, item: &gtk::ListItem) {
    if let Some(face) = EntryFace::of(item) {
        let is_chosen = item.item().is_some() && item.item() == row.selected_item();
        face.check.set_opacity(if is_chosen { 1.0 } else { 0.0 });
    }
}
