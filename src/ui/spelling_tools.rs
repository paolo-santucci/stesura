//! Spell checking on the page of an open book (LNG-03, FR-26).
//!
//! 'Check Spelling' (Ctrl+; or F7) underlines the misspelled words, and is off
//! whenever a book opens. The context menu of the text then offers, at such a
//! word, its suggestions and 'Add to Personal Words'; at a personal word it
//! offers to take it away. Shift+F10 and the Menu key open the same menu at the
//! caret.
//!
//! Nothing is corrected by itself: a suggestion the author picks is one edit of
//! the session, with its own Undo. The personal words and the language belong
//! to the library (`custom-words.toml`), so they are the same in every book.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::{Rc, Weak};

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use stesura_core::spelling::{Language, Speller};
use stesura_core::storage::{Library, SpellingSettings};
use stesura_core::Result;

use super::accelerators::{page_shortcuts, SHORTCUTS};
use super::book_editor::BookEditor;
use super::hosts::menu_host::table_entry;
use super::hosts::slots::MANUSCRIPT_VIEW;
use super::hosts::HostItem;
use super::page_area::PageArea;
use super::page_spelling::{PageSpelling, PageWord};
use super::window_actions::WindowActions;
use super::{before_input, error_text};

/// The place of the menu entry in its section: after the entries of mockup 12.
const MENU_ORDER: u32 = 900;
/// The widget name of the entry a key starts at, which the keyboard smoke waits for:
/// GTK gives the focus to an entry of its own first.
const WORD_ENTRY: &str = "word-menu";

/// The spelling tools of one open book.
pub(super) struct SpellingTools {
    editor: Weak<BookEditor>,
    library: Library,
    show_toast: Rc<dyn Fn(&adw::Toast)>,
    page: Rc<PageSpelling>,
    toggle: gio::SimpleAction,
    actions: WindowActions,
    /// The entries for the word the context menu opened at.
    suggestions: gio::Menu,
    personal: gio::Menu,
    /// The misspelled word the menu opened at.
    word: RefCell<Option<PageWord>>,
}

impl SpellingTools {
    /// Adds the actions to `map`, the entry to the main menu, and the entries of
    /// the word to `context_menu`.
    pub(super) fn install(
        editor: &Rc<BookEditor>,
        library: Library,
        map: &impl IsA<gio::ActionMap>,
        context_menu: &gio::Menu,
        show_toast: Rc<dyn Fn(&adw::Toast)>,
    ) -> Rc<Self> {
        let this = Rc::new_cyclic(|weak: &Weak<Self>| {
            let mut actions = WindowActions::default();
            let toggle =
                gio::SimpleAction::new_stateful("check-spelling", None, &false.to_variant());
            toggle.connect_activate({
                let weak = weak.clone();
                move |_, _| {
                    if let Some(this) = weak.upgrade() {
                        this.toggle();
                    }
                }
            });
            actions.keep(map, toggle.clone());
            // The three commands of the menu name the word they are about.
            let mut add = |name: &str, run: fn(&Self, &str)| {
                let action = gio::SimpleAction::new(name, Some(glib::VariantTy::STRING));
                let weak = weak.clone();
                action.connect_activate(move |_, target| {
                    let word = target.and_then(|value| value.str());
                    if let (Some(this), Some(word)) = (weak.upgrade(), word) {
                        run(&this, word);
                    }
                });
                actions.keep(map, action);
            };
            add("replace-misspelling", Self::replace);
            add("add-personal-word", Self::add_word);
            add("remove-personal-word", Self::remove_word);
            Self {
                editor: Rc::downgrade(editor),
                library,
                show_toast,
                page: PageSpelling::connect(editor),
                toggle,
                actions,
                suggestions: gio::Menu::new(),
                personal: gio::Menu::new(),
                word: RefCell::new(None),
            }
        });
        // The underlines are out of sight while another view is shown.
        let hosts = &editor.page().hosts;
        hosts
            .views
            .stack()
            .bind_property("visible-child-name", &this.toggle, "enabled")
            .transform_to(|_, name: Option<String>| Some(name.as_deref() == Some(MANUSCRIPT_VIEW)))
            .sync_create()
            .build();
        let entry = table_entry(SHORTCUTS, "win.check-spelling", MENU_ORDER, false);
        hosts
            .register("main-menu.view", HostItem::Menu(entry))
            .expect("the spelling entry is registered once per book");
        for shortcut in page_shortcuts("win.check-spelling") {
            editor
                .page()
                .area
                .capture_shortcuts()
                .add_shortcut(shortcut);
        }
        // The text view shows Ctrl+; beside its Insert Emoji entry; the key that
        // still opens that chooser is Ctrl+.
        let emoji = gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("<Primary>period"),
            Some(gtk::NamedAction::new("misc.insert-emoji")),
        );
        let emoji_keys = gtk::ShortcutController::new();
        emoji_keys.add_shortcut(emoji);
        editor.view().add_controller(emoji_keys);
        context_menu.append_section(None, &this.suggestions);
        context_menu.append_section(None, &this.personal);
        this.follow_context_menu(&editor.page().area);
        this
    }

    /// Removes the actions from `map`.
    pub(super) fn uninstall(&self, map: &impl IsA<gio::ActionMap>) {
        self.actions.remove_from(map);
    }

    /// Goes on with the language the author has just chosen.
    pub(super) fn language_changed(&self) {
        if self.page.is_on() && !self.turn_on() {
            self.toggle();
        }
    }

    /// The check of the page, for the smoke.
    pub(super) fn page(&self) -> &Rc<PageSpelling> {
        &self.page
    }

    /// Fills the entries of the word just before the text opens its context menu,
    /// for each way it opens and whichever layout is on screen. The handlers run
    /// in the capture phase, ahead of the text's own, and let the event go on.
    fn follow_context_menu(self: &Rc<Self>, area: &PageArea) {
        let click = gtk::GestureClick::builder()
            .button(gdk::BUTTON_SECONDARY)
            .propagation_phase(gtk::PropagationPhase::Capture)
            .build();
        let weak = Rc::downgrade(self);
        click.connect_pressed(move |gesture, _, x, y| {
            let area = gesture.widget().and_downcast::<PageArea>();
            if let (Some(this), Some(area)) = (weak.upgrade(), area) {
                this.fill_menu(area.surface().offset_at(x, y));
            }
        });
        area.add_controller(click);

        // A long press opens the menu of the pages on a touch screen.
        let press = gtk::GestureLongPress::builder()
            .touch_only(true)
            .propagation_phase(gtk::PropagationPhase::Capture)
            .build();
        let weak = Rc::downgrade(self);
        press.connect_pressed(move |gesture, x, y| {
            let area = gesture.widget().and_downcast::<PageArea>();
            if let (Some(this), Some(area)) = (weak.upgrade(), area) {
                this.fill_menu(area.surface().offset_at(x, y));
            }
        });
        area.add_controller(press);

        let keys = gtk::EventControllerKey::builder()
            .propagation_phase(gtk::PropagationPhase::Capture)
            .build();
        let weak = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            let opens = key == gdk::Key::Menu
                || (key == gdk::Key::F10 && modifiers.contains(gdk::ModifierType::SHIFT_MASK));
            if let (true, Some(this)) = (opens, weak.upgrade()) {
                let editor = this.editor.upgrade();
                this.fill_menu(editor.map(|editor| editor.view().buffer().cursor_position()));
                let weak = Rc::downgrade(&this);
                before_input::run(move || {
                    if let Some(this) = weak.upgrade() {
                        this.focus_word_entry();
                    }
                });
            }
            glib::Propagation::Proceed
        });
        area.add_controller(keys);
    }

    /// Shows in the context menu what can be done with the word at `offset`.
    pub(super) fn fill_menu(&self, offset: Option<i32>) {
        self.suggestions.remove_all();
        self.personal.remove_all();
        let word = offset.and_then(|offset| self.page.misspelling_at(offset));
        if let Some(word) = &word {
            for suggestion in self.page.suggestions(&word.text) {
                self.suggestions.append_item(&item(
                    &suggestion,
                    "win.replace-misspelling",
                    &suggestion,
                ));
            }
            self.personal.append_item(&item(
                &gettext("Add to Personal Words"),
                "win.add-personal-word",
                &word.text,
            ));
        } else if let Some(known) = offset.and_then(|offset| self.page.personal_word_at(offset)) {
            self.personal.append_item(&item(
                &gettext("Remove From Personal Words"),
                "win.remove-personal-word",
                &known,
            ));
        }
        self.word.replace(word);
    }

    /// Starts the open context menu at the first entry for the word it is about,
    /// when a key opened it.
    ///
    /// The text view puts its own entries before those of an application, so the
    /// first suggestion would be ten keys away, against the three steps of the
    /// specification for the whole correction (BEN-09).
    fn focus_word_entry(&self) {
        let Some(editor) = self.editor.upgrade() else {
            return;
        };
        let sections = [&self.suggestions, &self.personal];
        // GIO does not check the index, so an empty section must not be asked.
        let mut filled = sections.iter().filter(|section| section.n_items() > 0);
        let label = filled.find_map(|section| {
            let value = section.item_attribute_value(0, "label", Some(glib::VariantTy::STRING));
            value?.get::<String>()
        });
        let text = editor.surface().text();
        let menu =
            children(&text).find(|child| child.is::<gtk::PopoverMenu>() && child.is_mapped());
        let (Some(label), Some(menu)) = (label, menu) else {
            return;
        };
        if let Some(entry) = entry_named(&menu, &label) {
            entry.set_widget_name(WORD_ENTRY);
            entry.grab_focus();
        }
    }

    fn toggle(&self) {
        if self.page.is_on() {
            self.page.stop();
            self.toggle.set_state(&false.to_variant());
            self.announce(&gettext("Spell checking off"));
        } else if self.turn_on() {
            self.toggle.set_state(&true.to_variant());
            self.announce(&gettext("Spell checking on"));
        }
    }

    /// Checks the page in the language the author chose, or in that of the book.
    /// `false`, with a message, when there is no dictionary for it.
    fn turn_on(&self) -> bool {
        let Some(editor) = self.editor.upgrade() else {
            return false;
        };
        // A damaged list of words does not keep the author from checking.
        let settings = self.library.spelling_settings().unwrap_or_else(|error| {
            self.say(&error_text::message(&error));
            SpellingSettings::default()
        });
        let language = settings.language().or_else(|| {
            let session = editor.session().borrow();
            Language::for_text(&session.manifest().book.language)
        });
        let Some(language) = language else {
            self.say(&gettext(
                "No dictionary for the language of this book. Choose one in Preferences.",
            ));
            return false;
        };
        let words = settings.personal_words().iter().cloned();
        self.page.start(Speller::new(language, words));
        true
    }

    /// Writes `suggestion` in place of the word the menu opened at.
    fn replace(&self, suggestion: &str) {
        let (Some(editor), Some(word)) = (self.editor.upgrade(), self.word.take()) else {
            return;
        };
        // The menu was filled for a text that may have changed since.
        if self.page.misspelling_at(word.range.start).as_ref() != Some(&word) {
            return;
        }
        // As typed text, the new word goes in with the look of the character
        // before it, which is why the old one leaves after it. The user action
        // makes the two one step of the history.
        let buffer = editor.view().buffer();
        let Range { start, end } = word.range;
        buffer.begin_user_action();
        buffer.insert_interactive(&mut buffer.iter_at_offset(end), suggestion, true);
        buffer.delete_interactive(
            &mut buffer.iter_at_offset(start),
            &mut buffer.iter_at_offset(end),
            true,
        );
        buffer.end_user_action();
        let length = i32::try_from(suggestion.chars().count()).unwrap_or(0);
        buffer.place_cursor(&buffer.iter_at_offset(start + length));
    }

    fn add_word(&self, word: &str) {
        self.change_words(
            word,
            |settings| settings.add_personal_word(word),
            &gettext("“{word}” added to personal words"),
            "win.remove-personal-word",
        );
    }

    fn remove_word(&self, word: &str) {
        self.change_words(
            word,
            |settings| settings.remove_personal_word(word),
            &gettext("“{word}” removed from personal words"),
            "win.add-personal-word",
        );
    }

    /// Saves one change of the personal words, checks the page with them and
    /// says `done`, with `undo` as the action that takes the change back.
    fn change_words(
        &self,
        word: &str,
        change: impl FnOnce(&mut SpellingSettings) -> bool,
        done: &str,
        undo: &str,
    ) {
        let saved: Result<SpellingSettings> = self.library.change_spelling_settings(|settings| {
            change(settings);
        });
        match saved {
            Ok(settings) => {
                let words = settings.personal_words().iter().cloned();
                self.page.set_personal_words(words);
                let toast = adw::Toast::builder()
                    .title(done.replace("{word}", word))
                    .use_markup(false)
                    .button_label(gettext("Undo"))
                    .action_name(undo)
                    .action_target(&word.to_variant())
                    .build();
                (self.show_toast)(&toast);
            }
            Err(error) => self.say(&error_text::message(&error)),
        }
    }

    /// Shows `message` as a toast.
    fn say(&self, message: &str) {
        if let Some(editor) = self.editor.upgrade() {
            (editor.page().toast)(message);
        }
    }

    /// Tells assistive technology what a key did when nothing on screen may show
    /// it: a text without mistakes looks the same with the check on.
    fn announce(&self, message: &str) {
        if let Some(editor) = self.editor.upgrade() {
            editor.page().project.announce(message);
        }
    }
}

/// The direct children of `widget`, in order.
fn children(widget: &gtk::Widget) -> impl Iterator<Item = gtk::Widget> {
    std::iter::successors(widget.first_child(), gtk::Widget::next_sibling)
}

/// The entry of an open menu that says `label`. GTK does not export the type of
/// an entry; its words are in the property `text`.
fn entry_named(menu: &gtk::Widget, label: &str) -> Option<gtk::Widget> {
    children(menu).find_map(|child| {
        let words = child
            .find_property("text")
            .filter(|property| property.value_type() == glib::Type::STRING)
            .and_then(|_| child.property::<Option<String>>("text"));
        if words.as_deref() == Some(label) {
            return Some(child);
        }
        entry_named(&child, label)
    })
}

/// A menu item that runs `action` on `word`.
fn item(label: &str, action: &str, word: &str) -> gio::MenuItem {
    let item = gio::MenuItem::new(Some(label), None);
    item.set_action_and_target_value(Some(action), Some(&word.to_variant()));
    item
}
