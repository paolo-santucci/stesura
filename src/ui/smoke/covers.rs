//! Smoke scenario of the module Painted Covers (COV-02 to COV-04, E2E-14), in builds
//! that have it.
//!
//! The service is a small server on this computer and the keyring is in memory: a
//! smoke never reaches OpenAI, and never touches the keys of the person who runs it.
//! Nothing is printed, so the golden output of the build stays that of the shell; a
//! failed check panics.

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::{fs, thread};

use adw::prelude::*;
use gettextrs::gettext;
use gtk::{gdk, gio, glib};
use stesura_core::storage::{BookCovers, CoverChoice};
use uuid::Uuid;

use super::continuous_editor::{assert_no_toolkit_warnings, settle, wait_until, Rig};
use super::launch::find_named;
use super::output::{format, found, output};
use crate::ui::bookshelf::shelf_export::Source;
use crate::ui::cover::CoverText;
use crate::ui::covers::{replace_outside, Keyring, Outside, Service, SHELF};
use crate::ui::export_format::DOCUMENTS;
use crate::ui::exported_cover::ExportedCover;
use crate::ui::feature_state::ToggleContext;
use crate::ui::output_tools::Scope;

const FEATURE: &str = "covers";
const KEY: &str = "sk-synthetic-key";
const TITLE: &str = "Low Water";
const AUTHOR: &str = "E. Marini";

/// Runs the scenario.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeCovers")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gio::Cancellable>)
        .expect("the smoke application registers");
    let service = FakeService::start();
    let with = |keyring| Outside::new(keyring, Service::at(&service.address));
    let before = replace_outside(with(Keyring::Memory(RefCell::default())));
    covers_come_and_change(&app, &service);
    replace_outside(with(Keyring::Missing));
    paints_without_a_keyring(&app);
    replace_outside(before);
    assert_no_toolkit_warnings();
}

/// One request as the service saw it.
#[derive(Clone, Debug)]
struct Asked {
    path: String,
    head: String,
    body: String,
}

/// Answers as OpenAI does, with a small picture.
struct FakeService {
    address: String,
    asked: Arc<Mutex<Vec<Asked>>>,
    /// What to answer instead, as status and body.
    refusal: Arc<Mutex<Option<(u16, &'static str)>>>,
}

impl FakeService {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = format!("http://{}/v1", listener.local_addr().expect("its address"));
        let asked = Arc::<Mutex<Vec<Asked>>>::default();
        let refusal = Arc::<Mutex<Option<(u16, &'static str)>>>::default();
        let (seen, refused) = (Arc::clone(&asked), Arc::clone(&refusal));
        let picture = glib::base64_encode(&picture(40, 60, [30, 90, 120])).to_string();
        // Ends with the process.
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let refusal = *refused.lock().expect("the refusal");
                answer(stream, &seen, refusal, &picture);
            }
        });
        Self {
            address,
            asked,
            refusal,
        }
    }

    fn refuse(&self, refusal: Option<(u16, &'static str)>) {
        *self.refusal.lock().expect("the refusal") = refusal;
    }

    /// The requests since the last call.
    fn take(&self) -> Vec<Asked> {
        std::mem::take(&mut *self.asked.lock().expect("the requests"))
    }
}

fn answer(
    mut stream: TcpStream,
    seen: &Mutex<Vec<Asked>>,
    refusal: Option<(u16, &str)>,
    picture: &str,
) {
    let mut reader = BufReader::new(stream.try_clone().expect("the stream"));
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        if reader.read_line(&mut head).unwrap_or(0) == 0 {
            return;
        }
    }
    let length = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        let is_length = name.eq_ignore_ascii_case("content-length");
        is_length.then(|| value.trim().parse().ok())?
    });
    let mut body = vec![0; length.unwrap_or(0)];
    reader.read_exact(&mut body).expect("the body");
    let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
    let good = if path.ends_with("/responses") {
        r#"{"output":[{"type":"message","content":[{"type":"output_text","text":"A pier."}]}]}"#
            .to_owned()
    } else {
        format!(r#"{{"data":[{{"b64_json":"{picture}"}}]}}"#)
    };
    seen.lock().expect("the requests").push(Asked {
        path,
        head,
        body: String::from_utf8(body).expect("UTF-8"),
    });
    let (status, text) = refusal.unwrap_or((200, good.as_str()));
    let _ = write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{text}",
        text.len()
    );
}

/// A PNG of one colour.
fn picture(width: i32, height: i32, color: [u8; 3]) -> Vec<u8> {
    let pixels = color.repeat(usize::try_from(width * height).expect("a size"));
    let stride = usize::try_from(width * 3).expect("a size");
    let pixels = glib::Bytes::from_owned(pixels);
    gdk::MemoryTexture::new(width, height, gdk::MemoryFormat::R8g8b8, &pixels, stride)
        .save_to_png_bytes()
        .to_vec()
}

/// Turns the module on or off, as its switch in Preferences does.
fn switch(rig: &Rig, on: bool) {
    let context = ToggleContext {
        library: &rig.state.library,
        window: &rig.window,
        app: &rig.state.app,
        hosts: None,
    };
    let saved = rig.state.features.set(FEATURE, on, &context);
    saved.expect("the switch is saved");
    rig.state.refresh_library();
    settle();
}

fn add_book(rig: &Rig, title: &str, words: usize) -> Uuid {
    let library = &rig.state.library;
    let mut book = library.create(title, "en-US").expect("a book");
    let text = "tide ".repeat(words);
    library.save(&mut book, text.trim()).expect("the text");
    let id = book.manifest.book.id;
    library
        .change_book_details(id, |details| details.author = Some(AUTHOR.to_owned()))
        .expect("the author");
    id
}

fn tile(rig: &Rig, title: &str) -> gtk::Widget {
    let mut tiles = rig.state.shelf.rows().into_iter();
    let tile = tiles.find(|tile| tile.tooltip_text().as_deref() == Some(title));
    tile.expect("the book is on the shelf")
}

/// Opens the menu of the book with its key.
fn open_menu(rig: &Rig, title: &str) -> gtk::PopoverMenu {
    let tile = tile(rig, title);
    let keys = tile.observe_controllers();
    let shortcuts = keys.iter::<glib::Object>().flatten();
    let shortcuts = shortcuts.filter_map(|one| one.downcast::<gtk::ShortcutController>().ok());
    let mut all =
        shortcuts.flat_map(|one| one.iter::<glib::Object>().flatten().collect::<Vec<_>>());
    let open = all.find_map(|shortcut| {
        let shortcut = shortcut.downcast::<gtk::Shortcut>().ok()?;
        let is_menu = shortcut.trigger()?.to_str().contains("Menu");
        is_menu.then(|| shortcut.action())?
    });
    let open = open.expect("the key of the menu");
    open.activate(gtk::ShortcutActionFlags::empty(), &tile, None);
    settle();
    let popovers = found::<gtk::PopoverMenu>(&tile);
    popovers.last().expect("the menu").clone()
}

/// Whether the menu of the book has a line with `text`, which is no entry.
fn menu_says(rig: &Rig, title: &str, text: &str) -> bool {
    let popover = open_menu(rig, title);
    let labels = found::<gtk::Label>(&popover);
    let is_said = labels.iter().any(|label| label.label() == text);
    popover.popdown();
    settle();
    is_said
}

/// The entries about covers in the menu of the book, as they are on screen: `●` before
/// the chosen one and `-` before one that is off.
fn cover_menu(rig: &Rig, title: &str) -> Vec<String> {
    let popover = open_menu(rig, title);
    let known = [
        "New Cover",
        "Generated Cover",
        "Your Picture",
        "Painted Cover",
        "Choose Picture…",
        "Paint From the Text…",
        "Paint Again…",
    ]
    .map(gettext);
    let widgets = found::<gtk::Widget>(&popover).into_iter();
    let entries = widgets.filter(|widget| widget.type_().name() == "GtkModelButton");
    let entries = entries.filter_map(|entry| {
        let label = entry.property::<Option<String>>("text")?;
        let mark = match (entry.is_sensitive(), entry.property("active")) {
            (false, _) => "-",
            (_, true) => "●",
            _ => "",
        };
        known.contains(&label).then(|| format!("{mark}{label}"))
    });
    let entries = entries.collect();
    popover.popdown();
    settle();
    entries
}

fn run_on(rig: &Rig, title: &str, action: &str, target: Option<&str>) {
    let target = target.map(ToVariant::to_variant);
    let ran = tile(rig, title).activate_action(action, target.as_ref());
    ran.unwrap_or_else(|_| panic!("{action} runs"));
    settle();
}

fn covers(rig: &Rig, id: Uuid) -> BookCovers {
    rig.state.library.book_covers(id).expect("the covers")
}

fn shown(rig: &Rig, id: Uuid) -> CoverChoice {
    let covers = covers(rig, id);
    covers
        .shown()
        .map_or(CoverChoice::Generated, |shown| shown.0)
}

/// Opens the dialog of a painting and returns it with its field of the key.
fn paint_dialog(rig: &Rig) -> (adw::Dialog, Option<adw::PasswordEntryRow>) {
    run_on(rig, TITLE, "book.paint-cover", None);
    let dialog = || {
        let dialog = rig.window.visible_dialog();
        dialog.filter(|dialog| dialog.widget_name() == "paint-cover")
    };
    wait_until("the dialog of a painting", || dialog().is_some());
    let dialog = dialog().expect("the dialog");
    let key = find_named(dialog.upcast_ref(), "openai-key").and_downcast();
    (dialog, key)
}

fn press_paint(dialog: &adw::Dialog) {
    let paint = dialog.default_widget().and_downcast::<gtk::Button>();
    paint.expect("Paint").emit_clicked();
}

/// Whether a toast with `text` is on screen.
fn is_told(rig: &Rig, text: &str) -> bool {
    let labels = found::<gtk::Label>(&rig.state.toasts);
    labels.iter().any(|label| label.label() == text)
}

fn press_undo(rig: &Rig) {
    let undo = gettext("Undo");
    let buttons = found::<gtk::Button>(&rig.state.toasts).into_iter();
    let is_undo =
        |button: &gtk::Button| button.is_mapped() && button.label().as_deref() == Some(&*undo);
    buttons
        .filter(is_undo)
        .for_each(|button| button.emit_clicked());
}

/// Whether a file under `folder` holds `text`.
fn holds(folder: &Path, text: &str) -> bool {
    fs::read_dir(folder)
        .expect("the folder")
        .flatten()
        .any(|entry| {
            let path = entry.path();
            if path.is_dir() {
                return holds(&path, text);
            }
            let bytes = fs::read(&path).expect("the file");
            bytes
                .windows(text.len())
                .any(|part| part == text.as_bytes())
        })
}

fn covers_come_and_change(app: &adw::Application, service: &FakeService) {
    let rig = Rig::new(app);
    let id = add_book(&rig, TITLE, 1_200);
    add_book(&rig, "Salt Roads", 20);
    rig.state.refresh_library();
    wait_until("the words", || rig.state.shelf.words_of(id).is_some());

    // Off: one command, as every build has.
    let new_cover = gettext("New Cover");
    assert_eq!(cover_menu(&rig, TITLE), [new_cover.as_str()]);
    switch(&rig, true);
    let (choose, paint) = (gettext("Choose Picture…"), gettext("Paint From the Text…"));
    assert_eq!(cover_menu(&rig, TITLE), [&*new_cover, &*choose, &*paint]);
    wait_until("the words of both", || {
        let entries = cover_menu(&rig, "Salt Roads");
        entries.last() == Some(&format!("-{paint}"))
    });
    says_why_painting_is_off(&rig, id);

    paints_with_a_key(&rig, service, id);
    changes_between_covers(&rig, id);
    paints_again_and_takes_it_back(&rig, service, id);
    says_what_went_wrong(&rig, service, id);
    takes_a_picture(&rig, id);

    // Off again: the cover stays and so does the choice; what brings new ones is gone.
    switch(&rig, false);
    assert_eq!(shown(&rig, id), CoverChoice::Picture);
    let entries = cover_menu(&rig, TITLE);
    assert!(entries.contains(&format!("●{}", gettext("Your Picture"))));
    assert!(
        !entries.contains(&choose) && entries.len() == 3,
        "{entries:?}"
    );
    rig.finish();
}

/// The menu says why painting is off, and nothing while it is on (COV-03).
fn says_why_painting_is_off(rig: &Rig, id: Uuid) {
    let too_short = gettext("Needs a story of 1,000 words");
    let is_awaited = gettext("A cover is being painted");
    assert!(menu_says(rig, "Salt Roads", &too_short));
    assert!(!menu_says(rig, TITLE, &too_short));
    assert!(!menu_says(rig, TITLE, &is_awaited));
    rig.state.shelf.wait_for_cover(id, Some("…"));
    let off = format!("-{}", gettext("Paint From the Text…"));
    assert_eq!(cover_menu(rig, TITLE).last(), Some(&off));
    assert!(menu_says(rig, TITLE, &is_awaited));
    assert!(!menu_says(rig, TITLE, &too_short));
    rig.state.shelf.wait_for_cover(id, None);
    assert!(!menu_says(rig, TITLE, &is_awaited), "painting is on again");
}

/// Without a keyring the key is kept until the end, and the author is told (COV-04).
fn paints_without_a_keyring(app: &adw::Application) {
    let rig = Rig::new(app);
    let id = add_book(&rig, TITLE, 1_200);
    switch(&rig, true);
    let (dialog, key) = paint_dialog(&rig);
    key.expect("the field of the key").set_text(KEY);
    press_paint(&dialog);
    wait_until("the painted cover", || {
        shown(&rig, id) == CoverChoice::Painted
    });
    let warned = gettext("This computer has no keyring: Stesura forgets the key when it closes");
    wait_until("the warning", || is_told(&rig, &warned));
    let (dialog, key) = paint_dialog(&rig);
    assert!(key.is_none(), "the key is there until the end");
    dialog.close();
    settle();
    assert!(!holds(rig.root.path(), KEY) && !holds(rig.device.path(), KEY));
    rig.finish();
}

/// Nothing is sent before Paint, and then the text and the key alone (COV-03, COV-04).
fn paints_with_a_key(rig: &Rig, service: &FakeService, id: Uuid) {
    let (dialog, key) = paint_dialog(rig);
    let key = key.expect("the field of the key");
    let paint = dialog.default_widget().expect("Paint");
    assert!(!paint.is_sensitive(), "no key yet");
    key.set_text(&KEY.replace("-", " "));
    assert!(!paint.is_sensitive(), "not a key");
    key.set_text(&format!(" {KEY}\n"));
    assert!(paint.is_sensitive());
    assert!(service.take().is_empty(), "nothing is sent before Paint");
    press_paint(&dialog);
    let painting = gettext("Painting…");
    let is_painting = || {
        let labels = found::<gtk::Label>(&tile(rig, TITLE));
        labels
            .iter()
            .any(|label| label.is_visible() && label.label() == painting)
    };
    wait_until("the wait on the cover", is_painting);
    wait_until("the painted cover", || {
        shown(rig, id) == CoverChoice::Painted
    });
    wait_until("the toast", || {
        is_told(
            rig,
            &gettext("Cover painted for “{title}”").replace("{title}", TITLE),
        )
    });

    let asked = service.take();
    let paths: Vec<&str> = asked.iter().map(|one| one.path.as_str()).collect();
    assert_eq!(paths, ["/v1/responses", "/v1/images/generations"]);
    for one in &asked {
        assert!(one.head.contains(&format!("Authorization: Bearer {KEY}")));
        for private in [TITLE, AUTHOR, KEY] {
            assert!(!one.body.contains(private), "{private} was sent");
        }
    }
    assert!(asked[0].body.contains("tide tide"));
    assert!(asked[1].body.contains("A pier."));
    for folder in [rig.root.path(), rig.device.path()] {
        assert!(!holds(folder, KEY), "the key is in no file");
    }
}

/// The menu changes between the covers, and both stay (mockup 82).
fn changes_between_covers(rig: &Rig, id: Uuid) {
    let (generated, painted) = (gettext("Generated Cover"), gettext("Painted Cover"));
    let (again, choose) = (gettext("Paint Again…"), gettext("Choose Picture…"));
    let entries = cover_menu(rig, TITLE);
    let expected = [&generated, &format!("●{painted}"), &again, &choose];
    assert_eq!(entries.iter().collect::<Vec<_>>(), expected);
    run_on(rig, TITLE, "book.show-cover", Some("generated"));
    assert_eq!(shown(rig, id), CoverChoice::Generated);
    let entries = cover_menu(rig, TITLE);
    assert_eq!(entries[..2], [format!("●{generated}"), painted]);
    assert!(entries.contains(&gettext("New Cover")));
    run_on(rig, TITLE, "book.show-cover", Some("painted"));
    assert_eq!(shown(rig, id), CoverChoice::Painted);
}

/// The key is asked for once, and Undo puts the former painting back.
fn paints_again_and_takes_it_back(rig: &Rig, service: &FakeService, id: Uuid) {
    let first = covers(rig, id);
    let (dialog, key) = paint_dialog(rig);
    assert!(key.is_none(), "the key is kept");
    press_paint(&dialog);
    wait_until("another cover", || covers(rig, id) != first);
    // The toast of the first cover can still be on its way out, and its button does
    // nothing then.
    wait_until("the first cover again", || {
        press_undo(rig);
        covers(rig, id) == first
    });
    service.take();
}

/// A key that is refused is forgotten, and the cover stays.
fn says_what_went_wrong(rig: &Rig, service: &FakeService, id: Uuid) {
    let before = covers(rig, id);
    service.refuse(Some((401, r#"{"error":{"code":"invalid_api_key"}}"#)));
    let (dialog, _) = paint_dialog(rig);
    press_paint(&dialog);
    wait_until("the refusal", || {
        is_told(rig, &gettext("OpenAI does not accept this key"))
    });
    service.refuse(None);
    assert_eq!(covers(rig, id), before);
    assert_eq!(service.take().len(), 1);
    let (dialog, key) = paint_dialog(rig);
    assert!(key.is_some(), "the key is asked for again");
    dialog.close();
    settle();
}

/// A picture dropped on the book is its cover, as it is, also in the EPUB and, cut to the
/// size of the paper, in the paperback (COV-02).
fn takes_a_picture(rig: &Rig, id: Uuid) {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("harbour.png");
    let bytes = picture(80, 90, [200, 40, 20]);
    fs::write(&path, &bytes).expect("the picture");
    assert!(!(SHELF.take_file)(&rig.state, id, Path::new("draft.docx")));
    assert!((SHELF.take_file)(&rig.state, id, &path));
    wait_until("the picture", || shown(rig, id) == CoverChoice::Picture);
    let file = covers(rig, id).picture.expect("the picture");
    let kept = rig.state.library.read_book_cover(id, &file);
    assert_eq!(kept.expect("its bytes"), bytes);

    rig.state.open_book(id);
    let editor = rig.state.current.borrow().clone().expect("the book");
    settle();
    let epub = folder.path().join("book.epub");
    let export = output(rig).export().clone();
    export.write_to(Scope::Book, format(&editor, "epub"), epub.clone());
    wait_until("the EPUB", || !export.is_running());
    let epub = fs::read(epub).expect("the EPUB");
    // The cover is stored in the archive without compression.
    assert!(epub.windows(bytes.len()).any(|part| part == bytes));
    drop((editor, export));
    super::return_to_library(&rig.state);

    // The same from the shelf, where the book is not open.
    let manifest = rig.state.library.load(id).expect("the book").manifest;
    let text = CoverText::of_book(&manifest, &BookCovers::default());
    let from_shelf = folder.path().join("shelf.epub");
    let source = Source::Book(id);
    rig.state
        .write_from_shelf(source, text.clone(), DOCUMENTS[0], from_shelf.clone());
    wait_until("the EPUB from the shelf", || {
        !rig.state.is_exporting_from_shelf()
    });
    let epub = fs::read(from_shelf).expect("the EPUB");
    assert!(epub.windows(bytes.len()).any(|part| part == bytes));

    let renderer = rig.window.renderer().expect("a renderer");
    let from = (&rig.state.library, id);
    let front = ExportedCover::draw(text, from, &renderer, (50, 80)).expect("the cover");
    let front = front.into_front();
    assert_eq!((front.width(), front.height()), (50, 80));
    let mut download = gdk::TextureDownloader::new(&front);
    download.set_format(gdk::MemoryFormat::R8g8b8);
    let (pixels, _) = download.download_bytes();
    assert_eq!(pixels[..3], [200, 40, 20], "the picture fills the front");

    let page = (SHELF.preferences)(&rig.state);
    settle();
    assert!(!page.is_visible(), "no key to remove");
}
