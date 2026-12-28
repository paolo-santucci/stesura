//! The list of a row that chooses, with its entries in groups: a line between two groups
//! and a second line of text under an entry that needs one (mockups 59 and 63).
//!
//! It knows no setting. The row stores what the author chose.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Once;

use adw::prelude::*;
use gtk::gio;

/// The header of a group is only a line, and the first group has none: the space that
/// libadwaita keeps there is for a title.
const STYLE: &str =
    "popover list header.group-line, popover listview header.group-line { padding: 6px 0; }
popover list header.group-line.first, popover listview header.group-line.first { padding: 0; }";

static STYLED: Once = Once::new();

/// Gives the style to the display, once.
fn install_style() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    STYLED.call_once(|| {
        let provider = gtk::CssProvider::new();
        provider.load_from_string(STYLE);
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
}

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
    groups: gio::ListStore,
    /// The entries of every group, in the order of the list.
    entries: Rc<RefCell<Vec<ListEntry>>>,
}

impl ChoiceList {
    /// Gives `row` an empty list.
    pub(in crate::ui) fn on(row: &adw::ComboRow) -> Self {
        install_style();
        let groups = gio::ListStore::new::<gtk::StringList>();
        let entries = Rc::new(RefCell::new(Vec::new()));
        row.set_expression(Some(gtk::PropertyExpression::new(
            gtk::StringObject::static_type(),
            gtk::Expression::NONE,
            "string",
        )));
        row.set_list_factory(Some(&entry_factory(row, &entries)));
        row.set_header_factory(Some(&line_factory()));
        // A flattened list has a section for each of its groups.
        row.set_model(Some(&gtk::FlattenListModel::new(Some(groups.clone()))));
        Self { groups, entries }
    }

    /// Shows `groups`. The row then has its first entry selected.
    pub(in crate::ui) fn show(&self, groups: &[Vec<ListEntry>]) {
        // The rows read their notes as soon as the model changes.
        self.entries.replace(groups.concat());
        let lists: Vec<gtk::StringList> = groups
            .iter()
            .filter(|group| !group.is_empty())
            .map(|group| {
                let names: Vec<&str> = group.iter().map(|entry| entry.name.as_str()).collect();
                gtk::StringList::new(&names)
            })
            .collect();
        self.groups.splice(0, self.groups.n_items(), &lists);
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
    entries: &Rc<RefCell<Vec<ListEntry>>>,
) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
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
        item.set_child(Some(&face));
    });
    let (weak, entries) = (row.downgrade(), Rc::clone(entries));
    factory.connect_bind(move |_, item| {
        let (Some(item), Some(row)) = (item.downcast_ref::<gtk::ListItem>(), weak.upgrade()) else {
            return;
        };
        let Some(face) = EntryFace::of(item) else {
            return;
        };
        let entries = entries.borrow();
        // A search shows a part of the list, so the entry is found by its name.
        let shown = item.item().and_downcast::<gtk::StringObject>();
        let shown = shown.map(|shown| shown.string());
        let entry = entries
            .iter()
            .find(|entry| Some(entry.name.as_str()) == shown.as_deref());
        face.name.set_label(entry.map_or("", |entry| &entry.name));
        let note = entry.and_then(|entry| entry.note.as_deref());
        face.note.set_label(note.unwrap_or(""));
        face.note.set_visible(note.is_some());
        let chosen = row.selected_item().and_downcast::<gtk::StringObject>();
        let is_chosen = chosen.map(|chosen| chosen.string()) == shown;
        face.check.set_opacity(if is_chosen { 1.0 } else { 0.0 });
    });
    factory
}

/// Draws the line between two groups; the first group has none.
fn line_factory() -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, header| {
        if let Some(header) = header.downcast_ref::<gtk::ListHeader>() {
            header.set_child(Some(&gtk::Separator::new(gtk::Orientation::Horizontal)));
        }
    });
    factory.connect_bind(|_, header| {
        let header: Option<&gtk::ListHeader> = header.downcast_ref();
        if let Some((header, line)) = header.and_then(|it| Some((it, it.child()?))) {
            let is_first = header.start() == 0;
            line.set_visible(!is_first);
            if let Some(space) = line.parent() {
                space.add_css_class("group-line");
                if is_first {
                    space.add_css_class("first");
                } else {
                    space.remove_css_class("first");
                }
            }
        }
    });
    factory
}
