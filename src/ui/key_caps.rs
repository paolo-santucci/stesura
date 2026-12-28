//! Lists of keys that are not shortcuts of the application: plain letters, capitals and
//! pairs such as `gg`, which mean something only while a module is on (KEY-06; mockup
//! 46).
//!
//! `AdwShortcutLabel` shows accelerators, and an accelerator has no capital and no pair.
//! So each list row gets a stand-in with as many keys, and the caps of its label then
//! take the characters of the row.

use adw::prelude::*;
use std::rc::Rc;

/// One group of the list, with its own heading.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct KeyGroup {
    pub(super) title: String,
    /// What finds the rows of the group in a search, with their own words.
    pub(super) family: String,
    pub(super) rows: Vec<KeyRow>,
}

/// What some keys do, and the text of the cap of each.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct KeyRow {
    pub(super) label: String,
    pub(super) caps: &'static [&'static str],
}

/// The function keys that stand in for the first key of a row. No keyboard shortcut of
/// the application has one, so a label with it is known for what it is.
const STAND_INS: std::ops::RangeInclusive<usize> = 13..=35;

/// The accelerators that stand in for the keys of row `index` of all the groups.
fn stand_in(index: usize, row: &KeyRow) -> String {
    let key = STAND_INS.start() + index;
    debug_assert!(STAND_INS.contains(&key), "more rows than stand-ins");
    vec![format!("F{key}"); row.caps.len()].join(" ")
}

/// The rows of `groups`, each with its stand-in, one list for each group.
fn with_stand_ins(groups: &[KeyGroup]) -> Vec<Vec<(String, &KeyRow)>> {
    let mut index = 0;
    let mut number = |row| {
        let stand_in = stand_in(index, row);
        index += 1;
        (stand_in, row)
    };
    let numbered = groups.iter();
    numbered
        .map(|group| group.rows.iter().map(&mut number).collect())
        .collect()
}

/// The keys of `row` as a label.
pub(super) fn label(row: &KeyRow) -> adw::ShortcutLabel {
    let label = adw::ShortcutLabel::new(&stand_in(0, row));
    write_caps(&label, row.caps);
    label
}

/// Adds a section to `dialog` for each of `groups`.
pub(super) fn add_to(dialog: &adw::ShortcutsDialog, groups: Vec<KeyGroup>) {
    if groups.is_empty() {
        return;
    }
    let mut caps = Vec::new();
    for (group, rows) in groups.iter().zip(with_stand_ins(&groups)) {
        let section = adw::ShortcutsSection::new(Some(&group.title));
        for (stand_in, row) in rows {
            let item = adw::ShortcutsItem::new(&row.label, &stand_in);
            item.set_subtitle(&group.family);
            section.add(item);
            caps.push((stand_in, row.caps));
        }
        dialog.add(section);
    }
    let family = groups.first().map(|group| group.family.clone());
    let family = family.unwrap_or_default();
    let caps = Rc::new(caps);
    // The dialog makes its rows when it comes on the screen.
    let on_map = caps.clone();
    let its_family = family.clone();
    dialog.connect_map(move |dialog| {
        write_under(dialog.upcast_ref(), &on_map, &its_family);
    });
    // The search makes its rows again for every letter, before it tells of it.
    let entry = descendants(dialog.upcast_ref())
        .into_iter()
        .find_map(|widget| widget.downcast::<gtk::SearchEntry>().ok());
    if let Some(entry) = entry {
        let weak = dialog.downgrade();
        entry.connect_search_changed(move |_| {
            if let Some(dialog) = weak.upgrade() {
                write_under(dialog.upcast_ref(), &caps, &family);
            }
        });
    }
}

/// Writes the caps of every row under `widget` that has a stand-in. The subtitle that
/// lets a search find the row is not for the eye: the heading says it.
fn write_under(widget: &gtk::Widget, caps: &[(String, &'static [&'static str])], family: &str) {
    for widget in descendants(widget) {
        if let Some(label) = widget.downcast_ref::<adw::ShortcutLabel>() {
            let accelerator = label.accelerator();
            let row = caps.iter().find(|(stand_in, _)| *stand_in == accelerator);
            if let Some((_, caps)) = row {
                write_caps(label, caps);
            }
        } else if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            if label.has_css_class("subtitle") && label.label() == family {
                label.set_visible(false);
            }
        }
    }
}

/// Puts `caps` on the key caps of `label` and hides the signs between them.
fn write_caps(label: &adw::ShortcutLabel, caps: &[&str]) {
    let mut left = caps.iter();
    for widget in descendants(label.upcast_ref()) {
        let Some(part) = widget.downcast_ref::<gtk::Label>() else {
            continue;
        };
        let cap = if part.has_css_class("keycap") {
            left.next()
        } else {
            None
        };
        match cap {
            Some(cap) => part.set_label(cap),
            None => part.set_visible(false),
        }
    }
    let widget: &gtk::Widget = label.upcast_ref();
    widget.update_property(&[gtk::accessible::Property::Label(&caps.join(", "))]);
}

/// Every widget under `widget`, in the order of the tree.
fn descendants(widget: &gtk::Widget) -> Vec<gtk::Widget> {
    let mut found = Vec::new();
    let mut child = widget.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        found.push(widget.clone());
        found.extend(descendants(&widget));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_of_a_list_has_a_stand_in_of_its_own() {
        let row = |caps| KeyRow {
            label: "Row".into(),
            caps,
        };
        let group = |rows| KeyGroup {
            title: "Title".into(),
            family: "Family".into(),
            rows,
        };
        let groups = [
            group(vec![row(&["i", "a"]), row(&["Esc"])]),
            group(vec![row(&["gg", "G"])]),
        ];
        let stand_ins: Vec<Vec<String>> = with_stand_ins(&groups)
            .into_iter()
            .map(|rows| rows.into_iter().map(|(stand_in, _)| stand_in).collect())
            .collect();
        assert_eq!(stand_ins, [vec!["F13 F13", "F14"], vec!["F15 F15"]]);
    }
}
