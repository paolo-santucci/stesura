//! The button of the BOOK pane that shows the element of the line and chooses another
//! (SCR-02; mockups 77 and 78).

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gio, glib};
use stesura_core::editing_session::EditingSession;
use stesura_core::manuscript::ScriptElement;

use crate::ui::book_commands::BookCommands;
use crate::ui::style;

const ACTION: &str = "script-element";
const FULL_ACTION: &str = "win.script-element";
/// Space around the button and between what is in it (bible 3, `space.2` and `space.3`).
const SIDE: i32 = 12;
const GAP: i32 = 6;

/// An element the author can choose: its key in the action, which is no text of the
/// interface, and its accelerator.
struct Choice {
    element: ScriptElement,
    target: &'static str,
    accelerator: &'static str,
}

const TARGETS: [(&str, &str); 7] = [
    ("scene-heading", "<Primary>1"),
    ("action", "<Primary>2"),
    ("character", "<Primary>3"),
    ("parenthetical", "<Primary>4"),
    ("dialogue", "<Primary>5"),
    ("transition", "<Primary>6"),
    ("shot", "<Primary>7"),
];

fn choices() -> impl Iterator<Item = Choice> {
    let elements = ScriptElement::CHOICES.into_iter().zip(TARGETS);
    elements.map(|(element, (target, accelerator))| Choice {
        element,
        target,
        accelerator,
    })
}

/// The choice that stands for `element`, if the author can choose it.
fn choice_of(element: ScriptElement) -> Option<Choice> {
    let shown = match element {
        ScriptElement::ActionLine => ScriptElement::Action,
        other => other,
    };
    choices().find(|choice| choice.element.is_like(shown))
}

/// The name of `element`, as every writer of screenplays knows it.
fn name(element: ScriptElement) -> String {
    match element {
        ScriptElement::SceneHeading(_) => pgettext("screenplay element", "Scene Heading"),
        ScriptElement::Action | ScriptElement::ActionLine => {
            pgettext("screenplay element", "Action")
        }
        ScriptElement::Character => pgettext("screenplay element", "Character"),
        ScriptElement::Parenthetical => pgettext("screenplay element", "Parenthetical"),
        ScriptElement::Dialogue => pgettext("screenplay element", "Dialogue"),
        ScriptElement::Transition => pgettext("screenplay element", "Transition"),
        ScriptElement::Shot => pgettext("screenplay element", "Shot"),
        ScriptElement::Centered => pgettext("screenplay element", "Centered Text"),
        ScriptElement::PageBreak => gettext("Page Break"),
        ScriptElement::Title(_) => gettext("Title Page"),
    }
}

/// The menu of the seven elements, each a radio item with its key.
fn menu() -> gio::Menu {
    let menu = gio::Menu::new();
    for choice in choices() {
        let item = gio::MenuItem::new(Some(&name(choice.element)), None);
        let target = choice.target.to_variant();
        item.set_action_and_target_value(Some(FULL_ACTION), Some(&target));
        item.set_attribute_value("accel", Some(&choice.accelerator.to_variant()));
        menu.append_item(&item);
    }
    menu
}

/// The heading "Element" with the button under it.
pub(super) struct ElementButton {
    window: adw::ApplicationWindow,
    action: gio::SimpleAction,
    section: gtk::Box,
    button: gtk::MenuButton,
    name: gtk::Label,
    key: gtk::Label,
}

impl ElementButton {
    /// The button for `commands`, with its action on `window`.
    pub(super) fn new(window: &adw::ApplicationWindow, commands: BookCommands) -> Self {
        let action = gio::SimpleAction::new_stateful(
            ACTION,
            Some(glib::VariantTy::STRING),
            &"".to_variant(),
        );
        action.connect_activate(move |_, target| {
            let chosen = target.and_then(|target| target.str());
            let choice = choices().find(|choice| Some(choice.target) == chosen);
            if let Some(choice) = choice {
                commands.edit_selection(|session: &mut EditingSession, range, caret| {
                    session.set_script_element(range, caret, choice.element)
                });
            }
        });
        window.add_action(&action);

        let name = gtk::Label::builder().xalign(0.0).hexpand(true).build();
        name.add_css_class("heading");
        let key = gtk::Label::new(None);
        for class in ["caption", "dim-label", "numeric"] {
            key.add_css_class(class);
        }
        let content = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
        content.append(&name);
        content.append(&key);
        let button = gtk::MenuButton::builder()
            .child(&content)
            .always_show_arrow(true)
            .menu_model(&menu())
            .tooltip_text(gettext("Choose the Element of the Line"))
            .margin_start(SIDE)
            .margin_end(SIDE)
            .build();
        button.set_widget_name("script-element");
        let section = gtk::Box::new(gtk::Orientation::Vertical, 0);
        section.append(&style::pane_heading(&pgettext("pane heading", "Element")));
        section.append(&button);
        Self {
            window: window.clone(),
            action,
            section,
            button,
            name,
            key,
        }
    }

    /// The heading and the button, for the pane.
    pub(super) fn widget(&self) -> &gtk::Widget {
        self.section.upcast_ref()
    }

    /// Gives the elements their keys, or gives the keys up.
    pub(super) fn set_keys(&self, has_keys: bool) {
        let Some(app) = self.window.application() else {
            return;
        };
        for choice in choices() {
            let target = choice.target.to_variant();
            let detailed = gio::Action::print_detailed_name(FULL_ACTION, Some(&target));
            let keys: &[&str] = if has_keys { &[choice.accelerator] } else { &[] };
            app.set_accels_for_action(&detailed, keys);
        }
    }

    /// Shows `element` while the lines can be chosen, and nothing elsewhere.
    pub(super) fn follow(&self, element: Option<ScriptElement>, is_offered: bool) {
        self.section.set_visible(is_offered);
        self.action.set_enabled(is_offered && element.is_some());
        let Some(element) = element else {
            return;
        };
        let choice = choice_of(element);
        let target = choice.as_ref().map_or("", |choice| choice.target);
        if self.action.state().as_ref().and_then(|state| state.str()) != Some(target) {
            self.action.set_state(&target.to_variant());
        }
        let shown = name(element);
        if self.name.label() == shown {
            return;
        }
        self.name.set_label(&shown);
        let key = choice.and_then(|choice| gtk::accelerator_parse(choice.accelerator));
        let key = key.map(|(key, held)| gtk::accelerator_get_label(key, held));
        self.key.set_label(key.as_deref().unwrap_or_default());
        self.button
            .update_property(&[gtk::accessible::Property::Label(&shown)]);
    }
}

impl Drop for ElementButton {
    fn drop(&mut self) {
        self.window.remove_action(ACTION);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_element_has_the_key_of_its_place() {
        let keys: Vec<(String, &str)> = choices()
            .map(|choice| (name(choice.element), choice.accelerator))
            .collect();
        assert_eq!(keys.len(), 7);
        assert_eq!(keys[0], ("Scene Heading".to_owned(), "<Primary>1"));
        assert_eq!(keys[2], ("Character".to_owned(), "<Primary>3"));
        assert_eq!(keys[6], ("Shot".to_owned(), "<Primary>7"));
    }

    #[test]
    fn a_second_line_of_action_is_action() {
        let choice = choice_of(ScriptElement::ActionLine).map(|choice| choice.target);
        assert_eq!(choice, Some("action"));
        assert!(choice_of(ScriptElement::Centered).is_none());
    }
}
