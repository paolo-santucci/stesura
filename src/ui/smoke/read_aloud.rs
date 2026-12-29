//! Smoke scenarios of Read Aloud and Look Up (LNG-07; mockups 60, 61 and 84), in builds
//! that have the module, and on the pages of the page views where those are built too.
//!
//! The voice is a stand-in that speaks the protocol of Speech Dispatcher and ends a
//! sentence only when it is told to. Nothing is heard, opened or printed; a failed check
//! panics.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};

use adw::prelude::*;
use gettextrs::gettext;
use gtk::gdk::Key;

use gtk::{gio, glib};
use stesura_core::speech::Speed;
use stesura_core::storage::DeviceSettings;

use super::continuous_editor::{
    assert_agree, assert_no_toolkit_warnings, buffer_text, commit, descendants, place_caret, press,
    select, settle, switch_feature, wait_until, Rig,
};
use super::page_look::{choice_rows, open_preferences};
use super::spelling::tagged;
use crate::ui::book_editor::BookEditor;
use crate::ui::format_tags::READING;
use crate::ui::language_name::language_name;

const FEATURE: &str = "read-aloud";
const SOCKET: &str = "speech.sock";

/// Points the application at a socket of the smoke, where nothing listens yet. The folder
/// of the socket goes with the answer.
///
/// Call it before anything else of the smoke: it changes the environment.
///
/// # Errors
/// When there is no temporary folder, or the environment cannot be changed.
pub(super) fn silence_the_computer() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let folder = tempfile::tempdir()?;
    let address = format!("unix_socket:{}", folder.path().join(SOCKET).display());
    // SAFETY: the smoke calls this first, before GTK, GLib or any other thread starts, so
    // nothing reads the environment meanwhile.
    unsafe { glib::setenv("SPEECHD_ADDRESS", address, true)? };
    Ok(folder)
}

/// Runs the scenarios, with the socket in `folder`.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all(folder: &Path) {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeReadAloud")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    the_menu_offers_the_word_and_the_place(&app);
    without_a_voice_the_author_is_told(&app);
    let voice = Service::listen(&folder.join(SOCKET));
    the_sentence_of_now_is_marked_to_the_end(&app, &voice);
    the_author_stops_it(&app, &voice);
    it_ends_with_the_module_and_the_book(&app, &voice);
    preferences_have_the_voice(&app);
    #[cfg(feature = "page-views")]
    the_pages_follow_it(&app, &voice);
    assert_no_toolkit_warnings();
}

/// A text the stand-in was given, with who gave it.
struct Text {
    number: u32,
    /// Which client gave it, counted from 0, and where to tell about it.
    owner: usize,
    client: UnixStream,
}

#[derive(Default)]
struct Given {
    count: u32,
    queue: VecDeque<Text>,
    /// Every text, in order.
    said: Vec<String>,
}

/// The stand-in for the speech service. It has one voice, which speaks Italian.
struct Service {
    given: Arc<Mutex<Given>>,
}

impl Service {
    fn listen(path: &Path) -> Self {
        let listener = UnixListener::bind(path).expect("a socket");
        let given = Arc::new(Mutex::new(Given::default()));
        let shared = Arc::clone(&given);
        std::thread::spawn(move || {
            // One client after another, for as long as the smoke runs.
            for (id, client) in listener.incoming().map_while(Result::ok).enumerate() {
                let shared = Arc::clone(&shared);
                std::thread::spawn(move || serve(id, &client, &shared));
            }
        });
        Self { given }
    }

    fn given(&self) -> MutexGuard<'_, Given> {
        self.given.lock().expect("no thread failed")
    }

    /// Ends the sentence of now and begins the next.
    fn end_sentence(&self) {
        let mut given = self.given();
        let ended = given.queue.pop_front().expect("a sentence");
        tell(&ended, "702", "END");
        if let Some(next) = given.queue.front() {
            tell(next, "701", "BEGIN");
        }
    }

    fn is_silent(&self) -> bool {
        self.given().queue.is_empty()
    }

    /// What was said since the last call.
    fn said(&self) -> Vec<String> {
        std::mem::take(&mut self.given().said)
    }
}

fn tell(text: &Text, code: &str, word: &str) {
    let number = text.number;
    let news = format!("{code}-{number}\r\n{code}-1\r\n{code} {word}\r\n");
    // The client can be gone, which some scenarios are about.
    let _ = (&text.client).write_all(news.as_bytes());
}

/// Answers the commands of one client until it goes.
fn serve(id: usize, client: &UnixStream, given: &Mutex<Given>) {
    let mut lines = BufReader::new(client).lines().map_while(Result::ok);
    let answer = |text: &str| {
        let _ = (&*client).write_all(text.as_bytes());
    };
    while let Some(command) = lines.next() {
        match command.as_str() {
            "LIST OUTPUT_MODULES" => answer("250-smoke\r\n250 OK\r\n"),
            "SPEAK" => {
                answer("230 OK\r\n");
                let text: Vec<String> = lines.by_ref().take_while(|line| line != ".").collect();
                let mut given = given.lock().expect("no thread failed");
                given.count += 1;
                given.said.push(text.join("\n"));
                let number = given.count;
                answer(&format!("225-{number}\r\n225 OK\r\n"));
                let text = Text {
                    number,
                    owner: id,
                    client: client.try_clone().expect("the client"),
                };
                if given.queue.is_empty() {
                    tell(&text, "701", "BEGIN");
                }
                given.queue.push_back(text);
            }
            "CANCEL self" => {
                let mut given = given.lock().expect("no thread failed");
                let was_speaking = given.queue.front().is_some_and(|text| text.owner == id);
                given.queue.retain(|text| text.owner != id);
                if let Some(next) = given.queue.front().filter(|_| was_speaking) {
                    tell(next, "701", "BEGIN");
                }
                answer("213 OK\r\n");
            }
            "QUIT" => return,
            command if command.starts_with("LIST SYNTHESIS_VOICES") => {
                answer("249-Giulia\tit\tnone\r\n249 OK\r\n");
            }
            _ => answer("200 OK\r\n"),
        }
    }
}

fn open(app: &adw::Application, texts: &[&str]) -> (Rig, Rc<BookEditor>) {
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    let (editor, _) = rig.open(texts);
    (rig, editor)
}

/// The entries of the module in the context menu opened with a key at `offset`.
fn entries(editor: &BookEditor, offset: i32) -> Vec<(String, glib::Variant)> {
    place_caret(editor, offset);
    open_menu(editor)
}

/// As [`entries`], at the caret and the selection there are.
fn open_menu(editor: &BookEditor) -> Vec<(String, glib::Variant)> {
    assert!(!press(editor, Key::Menu, ""), "the text opens the menu");
    let menu = editor.view().extra_menu().expect("the context menu");
    let last = menu.item_link(menu.n_items() - 1, "section");
    let section = last.expect("a section");
    let entry = |place| {
        let value = |name| section.item_attribute_value(place, name, None);
        let label = value("label").and_then(|label| label.get());
        (label.expect("a label"), value("target").expect("a target"))
    };
    (0..section.n_items()).map(entry).collect()
}

fn read_from(rig: &Rig, offset: i32) {
    let action = rig.window.lookup_action("read-aloud");
    let action = action.expect("the module is on");
    action.activate(Some(&offset.to_variant()));
}

/// Waits until `sentence` is the one marked on the page.
fn wait_for(editor: &BookEditor, sentence: &str) {
    wait_until(sentence, || tagged(editor, READING) == [sentence]);
}

/// The button that stops the voice, while it is on screen.
fn stop_button(editor: &BookEditor) -> Option<gtk::Button> {
    let desk = editor.page().project.desk().upcast_ref();
    let mut widgets = descendants(desk).into_iter();
    widgets.find_map(|widget| {
        let button = widget.downcast::<gtk::Button>().ok()?;
        (button.widget_name() == "stop-reading").then_some(button)
    })
}

fn assert_ended(editor: &BookEditor, voice: &Service) {
    settle();
    wait_until("silence", || voice.is_silent());
    assert_eq!(tagged(editor, READING), [""; 0], "no sentence is marked");
    assert!(stop_button(editor).is_none(), "nothing to stop");
}

/// The entries say the word a dictionary has, or the words selected, and are there only
/// while the module is on.
fn the_menu_offers_the_word_and_the_place(app: &adw::Application) {
    let (rig, editor) = open(app, &["Ecco l’acqua del porto franco. — Sì."]);
    let labels = |entries: Vec<(String, glib::Variant)>| -> Vec<String> {
        entries.into_iter().map(|(label, _)| label).collect()
    };
    let found = entries(&editor, 9);
    assert_eq!(found[0].1.str(), Some("acqua"));
    assert_eq!(found[1].1.get(), Some(9));
    let look_up = gettext("Look Up “{word}”").replace("{word}", "acqua");
    let read = gettext("Read Aloud From Here");
    assert_eq!(labels(found), [look_up.as_str(), &read]);
    assert_eq!(labels(entries(&editor, 31)), [read.as_str()]);
    select(&editor, 17, 29);
    assert_eq!(open_menu(&editor)[0].1.str(), Some("porto franco"));

    let menu = editor.view().extra_menu().expect("the context menu");
    let sections = menu.n_items();
    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert_eq!(menu.n_items(), sections - 1);
    assert!(rig.window.lookup_action("look-up").is_none());
    assert!(rig.window.lookup_action("read-aloud").is_none());
    drop(editor);
    rig.finish();
}

fn without_a_voice_the_author_is_told(app: &adw::Application) {
    let (rig, editor) = open(app, &["Uno. Due."]);
    read_from(&rig, 0);
    let message = gettext("No voice for {language} on this computer");
    let message = message.replace("{language}", &language_name("it"));
    let is_told = || {
        let widgets = descendants(rig.state.toasts.upcast_ref());
        let mut labels = widgets
            .iter()
            .filter_map(|it| it.downcast_ref::<gtk::Label>());
        labels.any(|label| label.text() == message)
    };
    wait_until("the toast", is_told);
    assert!(stop_button(&editor).is_none());
    assert_eq!(tagged(&editor, READING), [""; 0]);
    drop(editor);
    rig.finish();
}

/// The voice goes on over what has no words and over the end of a chapter, reads what is
/// written while it speaks, and is done with the book.
fn the_sentence_of_now_is_marked_to_the_end(app: &adw::Application, voice: &Service) {
    let (rig, editor) = open(app, &["Uno. Due è qui.\n\nTre.", "Quattro."]);
    let text = buffer_text(&editor);
    read_from(&rig, 8);
    wait_for(&editor, "Due è qui.");
    assert!(stop_button(&editor).is_some());
    wait_until("the next", || voice.given().said.len() == 2);
    assert_eq!(voice.said(), ["Due è qui.", "Tre."]);
    assert_eq!(buffer_text(&editor), text, "reading changes no text");
    assert_agree(&editor, "while a voice reads");
    let end = editor.view().buffer().char_count();
    place_caret(&editor, end);
    commit(&editor, " Cinque.");
    voice.end_sentence();
    wait_for(&editor, "Tre.");
    voice.end_sentence();
    wait_for(&editor, "Quattro.");
    voice.end_sentence();
    wait_for(&editor, "Cinque.");
    assert_eq!(voice.said(), ["Quattro.", "Cinque."]);
    voice.end_sentence();
    wait_until("the end", || stop_button(&editor).is_none());
    assert_ended(&editor, voice);
    drop(editor);
    rig.finish();
}

fn the_author_stops_it(app: &adw::Application, voice: &Service) {
    let (rig, editor) = open(app, &["Uno. Due. Tre."]);
    read_from(&rig, 0);
    wait_for(&editor, "Uno.");
    stop_button(&editor).expect("the button").emit_clicked();
    assert_ended(&editor, voice);
    // From another place in place of the first.
    read_from(&rig, 0);
    wait_for(&editor, "Uno.");
    read_from(&rig, 11);
    wait_for(&editor, "Tre.");
    assert!(press(&editor, Key::Escape, ""), "Esc is for the voice");
    assert_ended(&editor, voice);
    assert!(!press(&editor, Key::Escape, ""), "and then no more");
    voice.said();
    drop(editor);
    rig.finish();
}

fn it_ends_with_the_module_and_the_book(app: &adw::Application, voice: &Service) {
    let (rig, editor) = open(app, &["Uno. Due. Tre."]);
    read_from(&rig, 0);
    wait_for(&editor, "Uno.");
    switch_feature(&rig, Some(&editor), FEATURE, false);
    assert!(voice.is_silent(), "at once");
    assert_ended(&editor, voice);
    switch_feature(&rig, Some(&editor), FEATURE, true);
    read_from(&rig, 0);
    wait_for(&editor, "Uno.");
    drop(editor);
    rig.finish();
    assert!(voice.is_silent(), "the book is closed");
    voice.said();
}

/// The voices of the computer are in Preferences while the module is on, and the choice
/// is kept.
fn preferences_have_the_voice(app: &adw::Application) {
    let (rig, editor) = open(app, &["Uno."]);
    let device = DeviceSettings::at(rig.device.path().to_path_buf());
    let dialog = open_preferences(&rig);
    let row = |title: String| choice_rows(&dialog, &title).remove(0);
    let (voice, speed) = (row(gettext("Voice")), row(gettext("Speed")));
    wait_until("the voice", || {
        voice.model().is_some_and(|model| model.n_items() == 2)
    });
    assert_eq!((voice.selected(), speed.selected()), (0, 1));
    voice.set_selected(1);
    speed.set_selected(2);
    let kept = device.speech().expect("the settings");
    assert_eq!(kept.speed, Speed::Faster);
    assert!(kept.voice.is_some_and(|voice| voice.language == "it"));
    voice.set_selected(0);
    let kept = device.speech().expect("the settings");
    assert_eq!(kept.voice, None);
    dialog.force_close();
    settle();
    switch_feature(&rig, Some(&editor), FEATURE, false);
    let dialog = open_preferences(&rig);
    let hidden = choice_rows(&dialog, &gettext("Voice"));
    assert!(hidden.iter().all(|row| !row.is_mapped()));
    dialog.force_close();
    settle();
    drop(editor);
    rig.finish();
}

/// The pages show the sentence and come after it.
#[cfg(feature = "page-views")]
fn the_pages_follow_it(app: &adw::Application, voice: &Service) {
    let long = "Una riga che riempie la pagina. ".repeat(200);
    let rig = Rig::new(app);
    switch_feature(&rig, None, FEATURE, true);
    switch_feature(&rig, None, "page-views", true);
    let (editor, _) = rig.open(&[&format!("{long}\nFine. Ultima.")]);
    let layouts = rig.window.lookup_action("page-layout");
    let layouts = layouts.expect("the module offers layouts");
    layouts.activate(Some(&crate::ui::paged::SINGLE.to_variant()));
    settle();
    let surface = editor.surface();
    let end = editor.view().buffer().char_count();
    wait_until("the pages", || surface.character_area(end - 12).is_some());
    assert!((surface.scroll().value()).abs() < 1.0);
    read_from(&rig, end - 12);
    wait_for(&editor, "Fine.");
    settle();
    let area = surface.character_area(end - 12).expect("a place");
    let height = surface.widget().height();
    assert!((0..height).contains(&area.y()), "the sentence is in view");
    // The author who goes elsewhere is left there.
    surface.scroll().set_value(0.0);
    settle();
    voice.end_sentence();
    wait_for(&editor, "Ultima.");
    settle();
    assert!((surface.scroll().value()).abs() < 1.0);
    voice.end_sentence();
    wait_until("the end", || stop_button(&editor).is_none());
    assert_ended(&editor, voice);
    drop(editor);
    rig.finish();
}
