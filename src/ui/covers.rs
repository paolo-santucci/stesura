//! The optional module Painted Covers: a picture of the author as the cover of a book
//! (COV-02), and covers painted from the text by OpenAI (COV-03, COV-04; mockups 69 to
//! 72 and 82).
//!
//! The shell shows the covers and changes between them, also while the module is off.
//! This module brings new ones in. It is the only part of Stesura that uses the
//! network, and it does so only after Paint was pressed in its dialog.

mod added;
mod choose;
mod dialog;
mod failure;
mod key_store;
mod preferences;
mod service;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gio, glib};
use stesura_core::cover_painting::{excerpt, PaintingError, MIN_WORDS};
use stesura_core::manuscript::Manuscript;
use stesura_core::storage::{CoverChoice, Library};
use uuid::Uuid;

use super::error_text::message;
use super::feature_modules::ShelfModuleUi;
use super::window::Workspace;
pub(super) use key_store::Keyring;
use key_store::{Kept, KeyStore};
pub(super) use service::Service;

const FEATURE_ID: &str = "covers";

/// What the module gives to the shelf. It gives nothing to an open book.
pub(super) const SHELF: ShelfModuleUi = ShelfModuleUi {
    feature_id: FEATURE_ID,
    add_actions,
    cover_entries,
    take_file,
    preferences: preferences::group,
};

/// What the module talks to: the keyring and the service.
#[derive(Clone)]
pub(super) struct Outside {
    keys: Rc<KeyStore>,
    service: Service,
}

impl Outside {
    pub(super) fn new(keyring: Keyring, service: Service) -> Self {
        Self {
            keys: Rc::new(KeyStore::new(keyring)),
            service,
        }
    }
}

thread_local! {
    /// One for the process: a key that no keyring takes is kept here until it ends.
    static OUTSIDE: RefCell<Outside> = RefCell::new(usual_outside());
}

/// The keyring of the system and OpenAI.
fn usual_outside() -> Outside {
    // The captures of the mockups have a service on this computer, and must not touch
    // the keyring of the person who takes them. A shipped build does not look.
    #[cfg(debug_assertions)]
    if let Ok(address) = std::env::var("STESURA_COVERS_AT") {
        return Outside::new(Keyring::Memory(RefCell::default()), Service::at(&address));
    }
    Outside::new(Keyring::System, Service::open_ai())
}

fn outside() -> Outside {
    OUTSIDE.with_borrow(Clone::clone)
}

/// Puts `outside` in the place of the keyring and the service, for a scenario, and
/// returns what was there.
pub(super) fn replace_outside(outside: Outside) -> Outside {
    OUTSIDE.replace(outside)
}

/// A command on one book.
type Command = fn(&Rc<Workspace>, Uuid);

fn add_actions(state: &Rc<Workspace>, id: Uuid, group: &gio::SimpleActionGroup) {
    let commands: [(&str, Command); 2] = [("choose-cover", choose::choose), ("paint-cover", ask)];
    for (name, run) in commands {
        let action = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(state);
        action.connect_activate(move |_, _| {
            if let Some(state) = weak.upgrade() {
                run(&state, id);
            }
        });
        group.add_action(&action);
    }
}

/// Painting comes first once there is a painted cover (mockup 82). While it is off, its
/// entry stands in a section of its own, whose heading says why (COV-03).
fn cover_entries(state: &Rc<Workspace>, id: Uuid, group: &gio::SimpleActionGroup) -> gio::Menu {
    let covers = state.library.book_covers(id).unwrap_or_default();
    let is_painted = covers.file(CoverChoice::Painted).is_some();
    let why_off = why_painting_is_off(state, id);
    let paint = group.lookup_action("paint-cover");
    if let Some(paint) = paint.and_downcast::<gio::SimpleAction>() {
        paint.set_enabled(why_off.is_none());
    }
    let choose = (gettext("Choose Picture…"), "book.choose-cover");
    let entries = if is_painted {
        [(gettext("Paint Again…"), "book.paint-cover"), choose]
    } else {
        [
            choose,
            (gettext("Paint From the Text…"), "book.paint-cover"),
        ]
    };
    let menu = gio::Menu::new();
    for (label, action) in entries {
        if why_off.is_none() {
            menu.append(Some(&label), Some(action));
            continue;
        }
        let section = gio::Menu::new();
        section.append(Some(&label), Some(action));
        let heading = why_off.as_deref().filter(|_| action == "book.paint-cover");
        menu.append_section(heading, &section);
    }
    menu
}

/// Why no cover of book `id` can be painted now; `None` when one can.
fn why_painting_is_off(state: &Rc<Workspace>, id: Uuid) -> Option<String> {
    if state.shelf.awaits_cover(id) {
        return Some(gettext("A cover is being painted"));
    }
    // Words that were not counted yet are looked at when the story is read.
    let words = state.shelf.words_of(id)?;
    (words < MIN_WORDS).then(|| gettext("Needs a story of 1,000 words"))
}

fn take_file(state: &Rc<Workspace>, id: Uuid, path: &Path) -> bool {
    let is_picture = choose::is_picture(path);
    if is_picture {
        choose::take(state, id, path.to_path_buf());
    }
    is_picture
}

/// Shows what painting a cover of book `id` means, and asks for the key when there is
/// none (mockup 70).
fn ask(state: &Rc<Workspace>, id: Uuid) {
    let state = Rc::clone(state);
    glib::spawn_future_local(async move {
        let has_key = outside().keys.key().await.is_some();
        let (Some(title), Some(window)) = (state.shelf.title_of(id), state.window.upgrade()) else {
            return;
        };
        let (weak, book) = (Rc::downgrade(&state), title.clone());
        let dialog = dialog::build(&title, has_key, move |typed| {
            if let Some(state) = weak.upgrade() {
                glib::spawn_future_local(paint(state, id, book.clone(), typed));
            }
        });
        dialog.present(Some(&window));
    });
}

/// Paints a cover of book `id` with the key just `typed` or the one that is kept. The
/// library and the open book are free meanwhile.
async fn paint(state: Rc<Workspace>, id: Uuid, title: String, typed: Option<String>) {
    if state.shelf.awaits_cover(id) {
        return;
    }
    let outside = outside();
    let key = match typed.clone() {
        Some(typed) => Some(typed),
        None => outside.keys.key().await,
    };
    let Some(key) = key else {
        return;
    };
    // The window can be closed: a picture that is paid for still arrives in the book.
    let hold = state.app.hold();
    state.shelf.wait_for_cover(id, Some(&gettext("Painting…")));
    let painted = paint_story(&outside, &state.library, id, &key).await;
    state.shelf.wait_for_cover(id, None);
    // The service took the key when it answered with anything but a refusal of it.
    if let Some(typed) = typed.filter(|_| painted.is_ok()) {
        if outside.keys.keep(typed).await == Kept::UntilTheEnd {
            state.tell(&gettext(
                "This computer has no keyring: Stesura forgets the key when it closes",
            ));
        }
    }
    match painted {
        Ok(picture) => {
            let title = gettext("Cover painted for “{title}”").replace("{title}", &title);
            // A book deleted meanwhile takes no cover, and nobody waits for it.
            if state.library.book_folder(id).is_dir() {
                added::add(&state, id, CoverChoice::Painted, picture, &title).await;
            }
        }
        Err(Failure::Story(text)) => state.tell(&text),
        Err(Failure::Painting(error)) => {
            if error == PaintingError::Key {
                outside.keys.forget().await;
            }
            state.tell(&failure::text(error));
        }
    }
    drop(hold);
}

/// Why there is no picture.
enum Failure {
    /// The story could not be read, or is too short. The text says it.
    Story(String),
    Painting(PaintingError),
}

/// Reads the story of book `id` and has it painted.
async fn paint_story(
    outside: &Outside,
    library: &Library,
    id: Uuid,
    key: &str,
) -> Result<Vec<u8>, Failure> {
    let library = library.clone();
    let read = gio::spawn_blocking(move || {
        let book = library.load(id)?;
        Manuscript::from_book(&book).map(|story| excerpt(&story))
    });
    let story = match read.await {
        Ok(Ok(Some(story))) => story,
        Ok(Ok(None)) => {
            return Err(Failure::Story(gettext(
                "A cover can be painted once the story has 1,000 words",
            )))
        }
        Ok(Err(error)) => return Err(Failure::Story(message(&error))),
        Err(_) => return Err(Failure::Painting(PaintingError::Answer)),
    };
    let painted = outside.service.paint(key, &story).await;
    painted.map_err(Failure::Painting)
}
