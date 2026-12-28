//! The screenplay (SCR-01 to SCR-05; mockups 77, 78 and 80): the elements of the lines and
//! their keys, the words suggested in grey, and the scenes in the BOOK pane. An optional
//! module, off by default.
//!
//! A screenplay opens and is saved whether or not this is on. The module adds what makes
//! writing one quick. What a key means and which words are suggested is decided by the
//! session, and each answer is one step of Undo.
//!
//! | File | What it owns |
//! |---|---|
//! | `elements` | the names of the elements, their keys and the button that chooses one |
//! | `keys` | Enter, Tab, Backspace and the keys of a suggestion |
//! | `scenes` | the scenes in the BOOK pane |
//! | `tally` | the scenes and their lengths, counted again when the text changes |

mod elements;
mod keys;
mod scenes;
mod tally;

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::gio;
use stesura_core::editing_session::EditingSession;
use stesura_core::key_order::Stage;
use stesura_core::manuscript::{Position, ScriptElement};
use stesura_core::page_style::{PageSettings, ScriptStyle};

use super::book_commands::BookCommands;
use super::corner_status::{CornerText, ScriptStatus};
use super::hosts::aid_host::{AidContext, WritingAid};
use super::hosts::menu_host::MenuEntry;
use super::hosts::{BookHosts, Books, HostError, HostItem, Owner};
use super::key_caps::{KeyGroup, KeyRow};
use super::look_store::LookStore;
use super::page_keys::{KeyPlace, KeyPress};
use super::typed_character::TypedCharacter;
use super::{error_text, look};
use elements::ElementButton;
use scenes::{Asked, ScenesPane};
use tally::Tally;

/// The registry id of the feature.
pub(super) const FEATURE_ID: &str = "screenplay";
const OWNER: Owner = Owner::Feature(FEATURE_ID);

const PAGE_BREAK_ACTION: &str = "script-page-break";
const PAGE_BREAK_KEY: &str = "<Primary>Return";
/// The places in the Format menu, after the marks of the letters.
const PAGE_BREAK_ORDER: u32 = 200;

/// A choice of how scripts are set, which all of the library share.
struct StyleChoice {
    action: &'static str,
    full_action: &'static str,
    order: u32,
    label: fn() -> String,
    field: fn(&mut ScriptStyle) -> &mut bool,
}

const STYLE_CHOICES: [StyleChoice; 2] = [
    StyleChoice {
        action: "script-underlined-headings",
        full_action: "win.script-underlined-headings",
        order: 210,
        label: || gettext("Underline Scene Headings"),
        field: |style| &mut style.underlines_headings,
    },
    StyleChoice {
        action: "script-continued",
        full_action: "win.script-continued",
        order: 220,
        label: || gettext("Mark Continued Speeches"),
        field: |style| &mut style.marks_continued,
    },
];

/// Registers what writes a screenplay. The pages and the cards of one come from their
/// own modules.
pub(super) fn install(hosts: &BookHosts) -> Result<(), HostError> {
    let aid = WritingAid {
        id: FEATURE_ID,
        owner: OWNER,
        start,
        keys: || vec![key_group()],
    };
    hosts.register("aid", HostItem::Aid(aid))?;
    let entry = |action, order, label, accelerator| {
        HostItem::Menu(MenuEntry {
            id: action,
            owner: OWNER,
            order,
            label,
            action,
            target: None,
            accelerator,
            hide_when_disabled: false,
            books: Books::Screenplays,
        })
    };
    let slot = "main-menu.format";
    let page_break: fn() -> String = || gettext("Page Break");
    hosts.register(
        slot,
        entry(
            "win.script-page-break",
            PAGE_BREAK_ORDER,
            page_break,
            Some(PAGE_BREAK_KEY),
        ),
    )?;
    for choice in &STYLE_CHOICES {
        let item = entry(choice.full_action, choice.order, choice.label, None);
        hosts.register(slot, item)?;
    }
    Ok(())
}

fn key_group() -> KeyGroup {
    let row = KeyRow {
        label: gettext("The elements, from Scene Heading to Shot"),
        caps: &["Ctrl+1", "\u{2026}", "Ctrl+7"],
    };
    KeyGroup {
        title: gettext("Screenplay"),
        family: gettext("Screenplay"),
        rows: vec![row],
    }
}

/// The module on one open screenplay.
struct Script {
    commands: BookCommands,
    window: adw::ApplicationWindow,
    button: ElementButton,
    pane: ScenesPane,
    page_break: gio::SimpleAction,
    tally: Tally,
    /// What the corners say; the corner reads it when it is asked to draw.
    status: Rc<Cell<ScriptStatus>>,
    /// Where the words in grey are shown.
    ghost: Cell<Option<Position>>,
    /// Where the author refused them.
    refused: Cell<Option<Position>>,
    /// The element of the caret when the screen was last brought up to date.
    element: Cell<Option<ScriptElement>>,
    /// What lives as long as the module does.
    held: RefCell<Vec<Box<dyn Any>>>,
}

fn start(context: &AidContext) -> Box<dyn Any> {
    if !context.text.is_script {
        return Box::new(());
    }
    let commands = context.commands.clone();
    let status = Rc::new(Cell::new(ScriptStatus::default()));
    let button = ElementButton::new(&context.window, commands.clone());
    let pane = ScenesPane::new(button.widget());
    let page_break = gio::SimpleAction::new(PAGE_BREAK_ACTION, None);
    let run = commands.clone();
    page_break.connect_activate(move |_, _| {
        run.edit(EditingSession::insert_page_break);
    });
    context.window.add_action(&page_break);
    let script = Rc::new(Script {
        commands: commands.clone(),
        window: context.window.clone(),
        button,
        pane,
        page_break,
        tally: Tally::default(),
        status: status.clone(),
        ghost: Cell::new(None),
        refused: Cell::new(None),
        element: Cell::new(None),
        held: RefCell::new(Vec::new()),
    });
    script.offer_styles(&context.looks);
    if let Some(app) = context.window.application() {
        app.set_accels_for_action("win.script-page-break", &[PAGE_BREAK_KEY]);
    }
    commands.set_views_keyless(true);
    script.button.set_keys(true);
    commands.show_in_book_pane(Some(script.pane.widget()));
    let weak = Rc::downgrade(&script);
    script.pane.connect_asked(move |asked| {
        if let Some(script) = weak.upgrade() {
            script.answer(asked);
        }
    });
    commands.set_corner(Some(Rc::new(move |state| {
        CornerText::of_script(status.get(), state)
    })));
    script.follow();
    commands.connect_refreshed(&script, Script::follow);
    let weak = Rc::downgrade(&script);
    look::connect_changed(script.pane.widget(), move |_| {
        if let Some(script) = weak.upgrade() {
            script.follow();
        }
    });
    let typed: Option<TypedCharacter> = commands.connect_typed(
        |_, character| matches!(character, '.' | ' ' | ':' | '(' | ')'),
        |commands| {
            commands.edit(EditingSession::script_typed);
        },
    );
    let keys: Option<KeyPlace> = context.text.area.upgrade().map(|area| {
        let weak = Rc::downgrade(&script);
        let takes = move |press: &KeyPress| {
            let script = weak.upgrade();
            script.is_some_and(|script| keys::takes(&script, press))
        };
        area.keys().add(Stage::Block, takes, || {})
    });
    script.held.borrow_mut().push(Box::new((typed, keys)));
    Box::new(script)
}

impl Script {
    /// Adds the actions of the choices that all the scripts of the library share.
    fn offer_styles(&self, looks: &LookStore) {
        for choice in &STYLE_CHOICES {
            let is_on = *(choice.field)(&mut look::current().library.script);
            let action = gio::SimpleAction::new_stateful(choice.action, None, &is_on.to_variant());
            let (looks, commands) = (looks.clone(), self.commands.clone());
            action.connect_activate(move |action, _| {
                let is_on = action.state().and_then(|state| state.get::<bool>());
                let wanted = !is_on.unwrap_or_default();
                let change = |page: &mut PageSettings| *(choice.field)(&mut page.script) = wanted;
                match looks.change_library(change) {
                    Ok(()) => action.set_state(&wanted.to_variant()),
                    Err(error) => commands.say(&error_text::message(&error)),
                }
            });
            self.window.add_action(&action);
        }
    }

    /// Brings the element, the scenes, the corners and the suggestion up to date with the
    /// caret and the text.
    fn follow(&self) {
        let Some(caret) = self.commands.caret() else {
            return;
        };
        let style = look::current().library.script;
        let read = self.commands.read(|session| {
            let element = session.script_element(caret);
            let counted = self.tally.of(session.manuscript(), style);
            (element, counted, session.script_suggestion(caret))
        });
        let Some((element, Some(counted), suggestion)) = read else {
            return;
        };
        self.element.set(element);
        let on_page = self.commands.shows_manuscript();
        let on_title = element.is_some_and(ScriptElement::is_title);
        let scene = counted.scene_at(caret.offset);
        self.button.follow(element, on_page && !on_title);
        self.page_break.set_enabled(on_page && !on_title);
        self.pane.show(&counted, on_title, scene);

        let place = self.commands.script_place();
        let status = ScriptStatus {
            on_title,
            scene: scene.map(|index| index + 1),
            scenes: counted.scenes.len(),
            page: place.and_then(|place| place.page),
            pages: place.map_or(counted.counts.pages, |place| place.pages),
        };
        if self.status.replace(status) != status {
            self.commands.refresh_corner();
        }

        if self.refused.get() != Some(caret) {
            self.refused.set(None);
        }
        let is_wanted = on_page && !self.commands.has_selection() && self.refused.get().is_none();
        let words = suggestion.filter(|_| is_wanted).map(|found| found.rest);
        self.ghost.set(words.as_ref().map(|_| caret));
        self.commands.show_ghost(words.as_deref());
    }

    /// Whether words in grey are shown at the caret.
    fn has_ghost(&self) -> bool {
        self.ghost.get().is_some() && self.ghost.get() == self.commands.caret()
    }

    /// Writes the words in grey into the text.
    fn accept_ghost(&self) -> bool {
        self.has_ghost() && self.commands.edit(EditingSession::accept_script_suggestion)
    }

    /// Takes the words in grey away until the caret moves.
    fn refuse_ghost(&self) -> bool {
        if !self.has_ghost() {
            return false;
        }
        self.refused.set(self.ghost.take());
        self.commands.show_ghost(None);
        true
    }

    /// Does what the author asked for in the BOOK pane.
    fn answer(&self, asked: Asked) {
        let Some(counted) = self.tally.last() else {
            return;
        };
        let chapter = counted.chapter;
        let start = |offset| Position { chapter, offset };
        match asked {
            Asked::TitlePage => {
                self.commands
                    .edit(|session, _| session.open_title_page(chapter));
                self.commands.go_to(start(0));
                self.commands.show_page();
            }
            Asked::Scene(index) => {
                if let Some(scene) = counted.scenes.get(index) {
                    self.commands.jump(start(scene.start));
                    self.commands.show_page();
                }
            }
            Asked::Move { from, to } => {
                let places = (counted.scenes.get(from), counted.scenes.get(to));
                if let (Some(from), Some(to)) = places {
                    let (from, to) = (from.place, to.place);
                    self.commands
                        .edit(|session, _| session.move_section(from, to));
                }
            }
            Asked::NewScene => {
                let own = self.commands.caret();
                let own = own.and_then(|caret| counted.scene_at(caret.offset));
                let place = counted.after(own);
                let is_made = self
                    .commands
                    .edit(|session, _| Ok(session.insert_section(place)?.1));
                if let Some(caret) = self.commands.caret().filter(|_| is_made) {
                    self.commands.jump(caret);
                }
            }
        }
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        self.window.remove_action(PAGE_BREAK_ACTION);
        for choice in &STYLE_CHOICES {
            self.window.remove_action(choice.action);
        }
        if let Some(app) = self.window.application() {
            app.set_accels_for_action("win.script-page-break", &[]);
        }
        // The keys of the elements first: the views have some of the same.
        self.button.set_keys(false);
        self.commands.set_views_keyless(false);
        self.commands.show_ghost(None);
        self.commands.show_in_book_pane(None);
        self.commands.set_corner(None);
    }
}

/// The heading of a scene, or what stands for one that is not written.
fn scene_name(heading: &str) -> String {
    if heading.is_empty() {
        return pgettext("a scene without a heading", "New scene");
    }
    heading.to_owned()
}
