//! Where prose stands: the two rows of the Format menu (EDT-05; bible 6.10, mockups 57
//! and 58). Part of the optional module Alignment and Other Fonts.
//!
//! The page and the exports show the alignment of a book whether or not this is on. The
//! module adds the commands: one for the paragraphs of the selection and one for all the
//! prose, which ends with a toast that has Undo.

use std::any::Any;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};
use stesura_core::manuscript::Alignment;

use super::book_commands::BookCommands;
use super::feature_modules::ModuleUi;
use super::hosts::aid_host::{AidContext, WritingAid};
use super::hosts::menu_host::{Choice, ChoiceRow};
use super::hosts::{BookHosts, Books, HostError, HostItem, Owner};

/// The registry id of the feature and the owner of what it registers.
const FEATURE_ID: &str = "alignment-fonts";
const OWNER: Owner = Owner::Feature(FEATURE_ID);

const PARAGRAPH_ACTION: &str = "align-paragraph";
const PROSE_ACTION: &str = "align-prose";

/// The entry of this module in `MODULES`.
pub(super) const UI: ModuleUi = ModuleUi {
    feature_id: FEATURE_ID,
    install,
};

/// The choices of both rows, named by the words of the file ([`Alignment::word`]).
const CHOICES: &[Choice] = &[
    Choice {
        target: "left",
        icon: "format-justify-left-symbolic",
        label: || gettext("Left"),
    },
    Choice {
        target: "center",
        icon: "format-justify-center-symbolic",
        label: || gettext("Center"),
    },
    Choice {
        target: "right",
        icon: "format-justify-right-symbolic",
        label: || gettext("Right"),
    },
    Choice {
        target: "justify",
        icon: "format-justify-fill-symbolic",
        label: || gettext("Justify"),
    },
];

fn install(hosts: &BookHosts) -> Result<(), HostError> {
    let aid = WritingAid {
        id: "alignment",
        owner: OWNER,
        start,
        keys: Vec::new,
    };
    hosts.register("aid", HostItem::Aid(aid))?;
    let rows = [
        ChoiceRow {
            id: "win.align-paragraph",
            owner: OWNER,
            order: 0,
            heading: || gettext("Align Paragraph"),
            action: "win.align-paragraph",
            choices: CHOICES,
            books: Books::Prose,
        },
        ChoiceRow {
            id: "win.align-prose",
            owner: OWNER,
            order: 10,
            heading: || gettext("Align All Prose"),
            action: "win.align-prose",
            choices: CHOICES,
            books: Books::Prose,
        },
    ];
    for row in rows {
        hosts.register("main-menu.format", HostItem::Choices(row))?;
    }
    Ok(())
}

/// The module on one open book.
struct Aligning {
    commands: BookCommands,
    window: adw::ApplicationWindow,
    /// Its state is where the paragraph of the caret stands, empty where the caret is
    /// in no prose.
    paragraph: gio::SimpleAction,
    /// Its state is where the prose of the book stands.
    prose: gio::SimpleAction,
}

fn start(context: &AidContext) -> Box<dyn Any> {
    let action = |name, run: fn(&BookCommands, Alignment)| {
        let action =
            gio::SimpleAction::new_stateful(name, Some(glib::VariantTy::STRING), &"".to_variant());
        let commands = context.commands.clone();
        action.connect_activate(move |_, target| {
            let word = target.and_then(|target| target.str());
            if let Some(alignment) = word.and_then(Alignment::from_word) {
                run(&commands, alignment);
            }
        });
        context.window.add_action(&action);
        action
    };
    let aligning = Rc::new(Aligning {
        commands: context.commands.clone(),
        window: context.window.clone(),
        paragraph: action(PARAGRAPH_ACTION, BookCommands::align_paragraphs),
        prose: action(PROSE_ACTION, align_prose),
    });
    aligning.follow();
    context
        .commands
        .connect_refreshed(&aligning, Aligning::follow);
    Box::new(aligning)
}

fn align_prose(commands: &BookCommands, alignment: Alignment) {
    let done = match alignment {
        Alignment::Left => gettext("All prose aligned left"),
        Alignment::Center => gettext("All prose centered"),
        Alignment::Right => gettext("All prose aligned right"),
        Alignment::Justify => gettext("All prose justified"),
    };
    commands.align_prose(alignment, &done);
}

impl Aligning {
    /// Shows in the menu where the paragraph and the book stand.
    fn follow(&self) {
        let word = |alignment: Option<Alignment>| alignment.map_or("", Alignment::word);
        self.paragraph.set_enabled(self.commands.shows_manuscript());
        self.paragraph
            .set_state(&word(self.commands.paragraph_alignment()).to_variant());
        // While a call holds the book the state stays; the next refresh sets it.
        if let Some(alignment) = self.commands.prose_alignment() {
            self.prose.set_state(&alignment.word().to_variant());
        }
    }
}

impl Drop for Aligning {
    fn drop(&mut self) {
        self.window.remove_action(PARAGRAPH_ACTION);
        self.window.remove_action(PROSE_ACTION);
    }
}
