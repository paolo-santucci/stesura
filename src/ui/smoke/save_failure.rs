//! Smoke scenarios of the save-failure banner and its reconcile paths (spec
//! 5.1.12, S6 and S7).
//!
//! Every failure is a real one: a book directory the process may not write, a
//! chapter file rewritten behind the session, a corrupt recovery record, and, in
//! a `fixture` build only, an interrupted save staged by the core fixture helper
//! or by hand. No hook exists in the production code, so a build without the
//! feature cannot reach any of them. The scenarios drive the window the author
//! sees: the banner is read from its widgets and its buttons are pressed through
//! the `banner` action group, which is the path a click takes.
//!
//! A failed assertion panics, so `--smoke` fails. One golden line is printed
//! after the assertions of each group, never before.

use crate::ui::book_editor::BookEditor;
use crate::ui::flush_pump::{decide_pump, PumpDecision};
use crate::ui::save_banner::{BannerAction, BannerModel};
use crate::ui::smoke::scenario_window;
use crate::ui::window::Workspace;
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use stesura_core::editing_session::{
    Clock, EditOutcome, EditSource, EditingSession, FlushState, SessionError, StorageFailure,
    StructuralRequest, TextEdit,
};
use stesura_core::manuscript::Position;
use stesura_core::storage::Library;
use uuid::Uuid;

/// How long a scenario waits for the main loop to reach a state.
const WAIT: Duration = Duration::from_secs(10);

/// The quiet period a failure that waits for the author must keep: longer than
/// the retry interval and the quiet period of the schedule, so an automatic
/// retry would show.
const QUIET: Duration = Duration::from_millis(1000);

/// The scenarios of this module, in the order of the golden output.
pub(super) fn run_all() {
    no_automatic_retry_over_ten_minutes_of_injected_clock();
    nothing_written_banner_retry_and_prose();
    external_change_keep_my_text();
    external_change_reload_and_reapply();
    unrecoverable_copy_and_guarded_close();
    unrecoverable_reopen_after_the_fault_is_fixed();
    one_close_request_closes_a_saved_book();
    one_close_request_saves_then_closes();
    one_close_request_closes_after_the_discard();
    println!("Save failure: banner, retry, reconcile, guarded close");
    #[cfg(feature = "fixture")]
    {
        recovery_required_is_recovered_and_the_text_kept();
        partial_publish_is_recovered_and_the_text_kept();
        println!("Save failure: partial publish recovered, text kept");
    }
}

// ----------------------------------------------------------------------------
// Rig and helpers
// ----------------------------------------------------------------------------

/// A window on a library of its own, with one book open.
struct Rig {
    root: tempfile::TempDir,
    window: adw::ApplicationWindow,
    state: Rc<Workspace>,
    id: Uuid,
    chapters: Vec<Uuid>,
}

impl Rig {
    /// A book with one chapter per entry of `texts`, opened in the window.
    fn new(texts: &[&str]) -> Rig {
        let app = gio::Application::default()
            .and_downcast::<adw::Application>()
            .expect("the smoke application is the default one");
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut opened = library.create("Fallimento", "it-IT").unwrap();
        let first = opened.manifest.chapters[0].id;
        library.save_chapter(&mut opened, first, texts[0]).unwrap();
        for text in &texts[1..] {
            library.append_chapter(&mut opened, None, text).unwrap();
        }
        let id = opened.manifest.book.id;
        let chapters = opened.manifest.chapters.iter().map(|c| c.id).collect();
        let (window, state) = scenario_window(&app, library);
        state.open_book(id);
        assert!(state.current.borrow().is_some(), "the book opens");
        Rig {
            root,
            window,
            state,
            id,
            chapters,
        }
    }

    fn editor(&self) -> Rc<BookEditor> {
        self.state.current.borrow().clone().expect("a book is open")
    }

    fn book_dir(&self) -> PathBuf {
        self.root.path().join("books").join(self.id.to_string())
    }

    fn journal(&self) -> PathBuf {
        self.book_dir().join(".pending-save.toml")
    }

    /// The raw file of chapter `index`.
    fn chapter_file(&self, index: usize) -> PathBuf {
        let editor = self.editor();
        let session = editor.session().borrow();
        self.book_dir()
            .join(&session.manifest().chapters[index].file)
    }

    /// The prose of every chapter on disk, joined by the virtual newline, read
    /// by a handle of its own.
    fn disk_text(&self) -> String {
        let book = self.state.library.load(self.id).unwrap();
        let prose: Vec<String> = self
            .chapters
            .iter()
            .map(|chapter| book.chapter_prose(*chapter).unwrap())
            .collect();
        prose.join("\n")
    }

    /// Makes the book directory refuse new files, and proves that it does.
    fn break_disk(&self) {
        fs::set_permissions(self.book_dir(), fs::Permissions::from_mode(0o555)).unwrap();
        assert!(
            fs::File::create(self.book_dir().join("probe")).is_err(),
            "the write fault needs a user that is not root"
        );
    }

    fn fix_disk(&self) {
        fs::set_permissions(self.book_dir(), fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Ends the scenario: a clean book returns to the library, then the window closes.
    fn finish(self) {
        if self.state.current.borrow().is_some() {
            super::return_to_library(&self.state);
        }
        assert!(self.state.current.borrow().is_none());
        self.window.close();
    }
}

/// The widget that has the keyboard focus in `window`.
fn focused(window: &adw::ApplicationWindow) -> Option<gtk::Widget> {
    gtk::prelude::GtkWindowExt::focus(window)
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    // Runs the loop until the condition holds, so timers and worker replies of
    // the flush pump are served the way they are in the application.
    while !done() {
        assert!(started.elapsed() < WAIT, "timed out waiting for {what}");
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Runs the main loop for `period` of real time.
fn run_loop_for(period: Duration) {
    let context = glib::MainContext::default();
    let started = Instant::now();
    while started.elapsed() < period {
        context.iteration(false);
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn drain_idle() {
    let context = glib::MainContext::default();
    while context.iteration(false) {}
}

fn buffer_text(editor: &BookEditor) -> String {
    let buffer = editor.view().buffer();
    buffer
        .slice(&buffer.start_iter(), &buffer.end_iter(), true)
        .to_string()
}

fn session_text(editor: &BookEditor) -> String {
    editor.session().borrow().manuscript().project().text
}

/// Types `text` at the end of the book through the buffer, as the keyboard does.
fn type_at_end(editor: &BookEditor, text: &str) {
    let buffer = editor.view().buffer();
    buffer.begin_user_action();
    let mut at = buffer.end_iter();
    buffer.insert(&mut at, text);
    buffer.end_user_action();
    drain_idle();
}

fn flush_state(editor: &BookEditor) -> FlushState {
    editor.session().borrow().flush_state().clone()
}

/// What the banner shows, read from its widgets.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    revealed: bool,
    title: String,
    /// The button label, then the entries of the menu beside it.
    actions: Vec<String>,
}

fn read_banner(editor: &BookEditor) -> Shown {
    let root = editor.page().banner.widget();
    let banner = root
        .first_child()
        .and_downcast::<adw::Banner>()
        .expect("the banner is the first child");
    let menu_button = banner
        .next_sibling()
        .and_downcast::<gtk::MenuButton>()
        .expect("the menu button follows the banner");
    let mut actions: Vec<String> = banner
        .button_label()
        .map(|label| label.to_string())
        .into_iter()
        .collect();
    if let Some(menu) = menu_button.menu_model() {
        for item in 0..menu.n_items() {
            let label = menu
                .item_attribute_value(item, "label", Some(glib::VariantTy::STRING))
                .and_then(|value| value.get::<String>())
                .expect("a menu entry has a label");
            actions.push(label);
        }
    }
    Shown {
        revealed: banner.is_revealed(),
        title: banner.title().to_string(),
        actions,
    }
}

fn labels(actions: &[BannerAction]) -> Vec<String> {
    actions.iter().map(|action| action.label()).collect()
}

fn banner_revealed(editor: &BookEditor) -> bool {
    read_banner(editor).revealed
}

/// Presses a banner action the way the button and the menu do.
fn press(editor: &BookEditor, action: &str) {
    let root = editor.page().banner.widget();
    root.activate_action(&format!("banner.{action}"), None)
        .expect("the banner action exists");
    drain_idle();
}

/// The model of the failure the session reports now.
fn failed_model(editor: &BookEditor) -> BannerModel {
    let state = flush_state(editor);
    assert!(
        matches!(state, FlushState::Failed(_)),
        "the session reports a failure"
    );
    BannerModel::from_state(&state)
}

/// FR-66: no path, OS text, file name or manuscript text reaches the banner or
/// its details. `secrets` are strings of this run that must not appear.
fn assert_clean_words(texts: &[&str], secrets: &[&str]) {
    for text in texts {
        assert!(!text.is_empty());
        for forbidden in secrets.iter().chain(
            [
                "/",
                "os error",
                "Permission denied",
                ".toml",
                ".md",
                "SEGRETO",
            ]
            .iter(),
        ) {
            assert!(!text.contains(forbidden), "{forbidden:?} in {text:?}");
        }
    }
}

/// Opens "Show Details", checks its words against the model and closes it.
fn check_details(rig: &Rig, secrets: &[&str]) {
    let editor = rig.editor();
    let model = failed_model(&editor);
    press(&editor, "show-details");
    let dialog = rig
        .window
        .visible_dialog()
        .and_downcast::<adw::AlertDialog>()
        .expect("the details dialog is shown");
    let heading = dialog.heading().unwrap().to_string();
    let body = dialog.body().to_string();
    assert_eq!(heading, model.heading);
    assert_eq!(body, model.details);
    assert_clean_words(&[&heading, &body, &model.title], secrets);
    dialog.force_close();
    wait_until("the details to close", || {
        rig.window.visible_dialog().is_none()
    });
}

fn clipboard_text(editor: &BookEditor) -> String {
    let slot: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let sink = slot.clone();
    editor
        .view()
        .clipboard()
        .read_text_async(None::<&gio::Cancellable>, move |result| {
            *sink.borrow_mut() = Some(
                result
                    .expect("the clipboard reads")
                    .map(|text| text.to_string())
                    .unwrap_or_default(),
            );
        });
    wait_until("the clipboard", || slot.borrow().is_some());
    let text = slot.borrow().clone().unwrap();
    text
}

fn find_button(root: &gtk::Widget, label: &str) -> Option<gtk::Button> {
    if let Some(button) = root.downcast_ref::<gtk::Button>() {
        if button.label().as_deref() == Some(label) {
            return Some(button.clone());
        }
    }
    // Depth-first over the children, looking for the button of that label.
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = find_button(&widget, label) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// FR-68: closing with a failed state keeps the window and the book, and asks
/// with 'Cancel' as the default. Returns the dialog.
fn close_and_get_the_guard(rig: &Rig) -> adw::AlertDialog {
    let before = rig.editor();
    rig.state.return_to_library();
    wait_until("the close wait to end", || !rig.state.closing.get());
    wait_until("the guard dialog", || rig.window.visible_dialog().is_some());
    let dialog = rig
        .window
        .visible_dialog()
        .and_downcast::<adw::AlertDialog>()
        .expect("the guard is an alert dialog");
    assert!(Rc::ptr_eq(&before, &rig.editor()), "the book stays open");
    assert_eq!(
        rig.state.stack.visible_child_name().as_deref(),
        Some("manuscript")
    );
    assert_eq!(dialog.default_response().as_deref(), Some("cancel"));
    assert_eq!(dialog.close_response().as_str(), "cancel");
    assert_eq!(
        dialog.response_appearance("discard"),
        adw::ResponseAppearance::Destructive
    );
    dialog
}

/// Presses the real button of `response`. The button is found by the label the
/// dialog itself holds for that response, so the same scenario runs in English
/// and in Italian (a literal label made the Italian smoke fail on "Annulla").
fn press_dialog_button(dialog: &adw::AlertDialog, response: &str) {
    let label = dialog.response_label(response);
    let button = find_button(dialog.upcast_ref::<gtk::Widget>(), label.as_str())
        .unwrap_or_else(|| panic!("the dialog has a button for {response:?} ({label:?})"));
    button.emit_clicked();
}

// ----------------------------------------------------------------------------
// The session on an injected clock
// ----------------------------------------------------------------------------

/// A clock that moves only when told to.
struct StepClock(Mutex<Instant>);

impl StepClock {
    fn advance(&self, by: Duration) {
        let mut now = self.0.lock().unwrap();
        *now += by;
    }
}

impl Clock for StepClock {
    fn now(&self) -> Instant {
        *self.0.lock().unwrap()
    }
}

/// FR-67, NFR-06: after `ExternalChange` and after `Unrecoverable` the session
/// starts no flush by itself, however much time passes. The session runs on a
/// clock that this scenario moves by ten minutes, one minute at a time.
fn no_automatic_retry_over_ten_minutes_of_injected_clock() {
    for unrecoverable in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let mut opened = library.create("Orologio", "it-IT").unwrap();
        let chapter = opened.manifest.chapters[0].id;
        library.save_chapter(&mut opened, chapter, "uno").unwrap();
        let id = opened.manifest.book.id;
        let directory = root.path().join("books").join(id.to_string());
        let chapter_file = directory.join(&opened.manifest.chapters[0].file);

        let clock = Arc::new(StepClock(Mutex::new(Instant::now())));
        let mut session = EditingSession::open_with_clock(library.clone(), id, clock.clone())
            .expect("the book opens");
        let at = Position { chapter, offset: 3 };
        let applied = session
            .replace(TextEdit {
                start: at,
                end: at,
                text: "abc",
                source: EditSource::Typing,
            })
            .expect("the edit applies");
        assert!(matches!(applied, EditOutcome::Applied { .. }));
        if unrecoverable {
            fs::write(directory.join(".pending-save.toml"), "SEGRETO-7f3a = [").unwrap();
        } else {
            let mut other = library.load(id).unwrap();
            library.save_chapter(&mut other, chapter, "xqzext").unwrap();
        }
        session.request_flush();
        let started = Instant::now();
        // The worker answers in real time; the clock is only the schedule's.
        while matches!(session.poll(), FlushState::Dirty) {
            assert!(started.elapsed() < WAIT, "the flush never answered");
            std::thread::sleep(Duration::from_millis(2));
        }
        let failure = match session.flush_state() {
            FlushState::Failed(failure) => failure.clone(),
            other => panic!("expected a failure, got {other:?}"),
        };
        assert_eq!(
            matches!(failure, StorageFailure::Unrecoverable { .. }),
            unrecoverable
        );
        assert_eq!(
            matches!(failure, StorageFailure::ExternalChange),
            !unrecoverable
        );

        let disk_before = fs::read(&chapter_file).unwrap();
        for _minute in 0..10 {
            clock.advance(Duration::from_secs(60));
            assert!(matches!(session.poll(), FlushState::Failed(_)));
            assert!(matches!(session.request_flush(), FlushState::Failed(_)));
            assert!(session.next_flush_deadline().is_none());
        }
        let state = session.flush_state().clone();
        assert_eq!(
            decide_pump(&state, session.next_flush_deadline(), clock.now()),
            PumpDecision::Disarm
        );
        assert_eq!(
            disk_before,
            fs::read(&chapter_file).unwrap(),
            "nothing was written"
        );
        drop(session);
    }
}

// ----------------------------------------------------------------------------
// S6: the banner, retry, reconcile and the guarded close
// ----------------------------------------------------------------------------

/// FR-60 to FR-63, FR-66, FR-69, NFR-06: a write that fails with nothing
/// published shows the banner without moving the focus, the text stays visible
/// and editable, a retry that fails keeps the banner, and a retry after the
/// fault is fixed clears it because the state is `Clean`.
fn nothing_written_banner_retry_and_prose() {
    let rig = Rig::new(&[""]);
    let editor = rig.editor();
    let focus = focused(&rig.window);
    assert_eq!(
        focus.as_ref(),
        Some(editor.view().upcast_ref::<gtk::Widget>()),
        "the view has the focus"
    );
    let chapter = rig.chapters[0];

    // A refused request before any failure is a `Rejected` and leaves no banner.
    let refused = editor
        .session()
        .borrow_mut()
        .execute(StructuralRequest::Rename {
            chapter: Uuid::new_v4(),
            title: None,
        });
    assert!(matches!(refused, Err(SessionError::Rejected(_))));
    editor.refresh_chrome();
    assert!(!banner_revealed(&editor));

    let typed = format!("abc{}", "é".repeat(247));
    for chunk in typed.chars().collect::<Vec<_>>().chunks(50) {
        type_at_end(&editor, &chunk.iter().collect::<String>());
    }
    assert_eq!(typed.chars().count(), 250);
    rig.break_disk();
    editor.pump().request_flush();
    wait_until("the banner", || banner_revealed(&editor));

    let shown = read_banner(&editor);
    assert_eq!(
        shown.actions,
        labels(&[BannerAction::TryAgain, BannerAction::ShowDetails])
    );
    assert!(matches!(
        flush_state(&editor),
        FlushState::Failed(StorageFailure::NothingWritten { .. })
    ));
    assert_eq!(shown.title, failed_model(&editor).title);
    assert_eq!(focused(&rig.window), focus, "the banner takes no focus");
    assert_eq!(buffer_text(&editor), typed);
    assert_eq!(session_text(&editor), typed);
    let root = rig.root.path().to_string_lossy().into_owned();
    assert_clean_words(&[&shown.title], &[&root, "abc"]);
    check_details(&rig, &[&root, "abc"]);

    // A structural command needs the barrier flush, which fails: the error
    // carries the failure, nothing changes and the banner stays.
    let blocked = editor
        .session()
        .borrow_mut()
        .execute(StructuralRequest::Rename {
            chapter,
            title: Some("Titolo".to_owned()),
        });
    assert!(matches!(
        blocked,
        Err(SessionError::Storage(StorageFailure::NothingWritten { .. }))
    ));
    editor.refresh_chrome();
    assert!(banner_revealed(&editor));
    assert_eq!(buffer_text(&editor), typed);

    // The prose is still editable: 50 more characters are accepted and Undo
    // takes exactly them back.
    editor.session().borrow_mut().close_group();
    let more = "x".repeat(50);
    type_at_end(&editor, &more);
    assert_eq!(buffer_text(&editor), format!("{typed}{more}"));
    assert_eq!(session_text(&editor), format!("{typed}{more}"));
    editor.session().borrow_mut().close_group();
    gio::prelude::ActionGroupExt::activate_action(&rig.window, "undo", None);
    drain_idle();
    assert_eq!(session_text(&editor), typed);
    assert_eq!(buffer_text(&editor), typed);

    // A retry while the fault lasts fails again and the banner stays.
    press(&editor, "try-again");
    run_loop_for(Duration::from_millis(300));
    assert!(banner_revealed(&editor));
    assert_eq!(buffer_text(&editor), typed);
    assert_eq!(focused(&rig.window), focus);

    // The fault is fixed: Try Again writes the text and the banner goes.
    rig.fix_disk();
    press(&editor, "try-again");
    wait_until("the banner to go", || {
        !banner_revealed(&editor) && matches!(flush_state(&editor), FlushState::Clean)
    });
    assert_eq!(rig.disk_text(), typed);
    assert_eq!(buffer_text(&editor), typed);
    assert_eq!(focused(&rig.window), focus);
    drop(editor);
    rig.finish();
}

/// After a failure that waits for the author, the loop runs for `QUIET` and
/// nothing is written and no timer is armed (FR-67).
fn assert_no_automatic_retry(editor: &BookEditor, file: &std::path::Path) {
    let before = fs::read(file).unwrap();
    let state = flush_state(editor);
    assert!(editor.session().borrow().next_flush_deadline().is_none());
    // Ten minutes after now the pump still arms nothing.
    assert_eq!(
        decide_pump(&state, None, Instant::now() + Duration::from_secs(600)),
        PumpDecision::Disarm
    );
    run_loop_for(QUIET);
    assert!(matches!(flush_state(editor), FlushState::Failed(_)));
    assert_eq!(fs::read(file).unwrap(), before);
}

/// Rewrites chapter `index` through a handle of its own, as an editor outside
/// Stesura would.
fn change_outside(rig: &Rig, index: usize, prose: &str) {
    let mut other = rig.state.library.load(rig.id).unwrap();
    rig.state
        .library
        .save_chapter(&mut other, rig.chapters[index], prose)
        .unwrap();
}

fn external_change_banner(rig: &Rig, typed: &str, on_disk: &str) -> Rc<BookEditor> {
    let editor = rig.editor();
    let focus = focused(&rig.window);
    type_at_end(&editor, "abc");
    change_outside(rig, 0, "xqzext");
    editor.pump().request_flush();
    wait_until("the banner", || banner_revealed(&editor));
    assert_eq!(
        read_banner(&editor).actions,
        labels(&[
            BannerAction::KeepMine,
            BannerAction::ReloadAndReapply,
            BannerAction::ShowDetails
        ])
    );
    assert!(matches!(
        flush_state(&editor),
        FlushState::Failed(StorageFailure::ExternalChange)
    ));
    assert_eq!(focused(&rig.window), focus, "the banner takes no focus");
    let root = rig.root.path().to_string_lossy().into_owned();
    assert_clean_words(&[&read_banner(&editor).title], &[&root, "abc", "xqzext"]);
    check_details(rig, &[&root, "abc", "xqzext"]);
    assert_eq!(buffer_text(&editor), typed);
    // Nothing starts by itself, and asking for a flush does not retry.
    assert_no_automatic_retry(&editor, &rig.chapter_file(0));
    editor.pump().request_flush();
    run_loop_for(Duration::from_millis(100));
    assert!(matches!(
        flush_state(&editor),
        FlushState::Failed(StorageFailure::ExternalChange)
    ));
    assert_eq!(rig.disk_text(), on_disk);
    editor
}

/// Whether some file under the book directory holds exactly `text`: the retained
/// copy that 'Keep My Text' writes.
fn some_file_holds(rig: &Rig, text: &str) -> bool {
    let mut pending = vec![rig.book_dir()];
    // Walks the book directory depth first, looking for one file of that text.
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if fs::read_to_string(&path).is_ok_and(|content| content.contains(text)) {
                return true;
            }
        }
    }
    false
}

/// FR-64: 'Keep My Text' retains the typed text beside the book and continues
/// from the file that changed outside Stesura, which is never overwritten; the
/// page shows the file, and the next flush writes what is typed from then on.
fn external_change_keep_my_text() {
    let rig = Rig::new(&["uno"]);
    let editor = external_change_banner(&rig, "unoabc", "xqzext");
    press(&editor, "keep-mine");
    wait_until("the banner to go", || {
        !banner_revealed(&editor) && matches!(flush_state(&editor), FlushState::Clean)
    });
    assert_eq!(rig.disk_text(), "xqzext");
    assert_eq!(session_text(&editor), "xqzext");
    assert_eq!(buffer_text(&editor), "xqzext");
    assert!(some_file_holds(&rig, "unoabc"), "the text is retained");
    type_at_end(&editor, "def");
    editor.pump().request_flush();
    wait_until("the next flush", || {
        matches!(flush_state(&editor), FlushState::Clean) && rig.disk_text() == "xqzextdef"
    });
    assert!(!banner_revealed(&editor));
    drop(editor);
    rig.finish();
}

/// FR-64: 'Load the File and Reapply My Edits' shows the file, with the edit of
/// a chapter that only this session changed put back on top, and writes it.
fn external_change_reload_and_reapply() {
    let rig = Rig::new(&["uno", "due"]);
    let editor = external_change_banner(&rig, "uno\ndueabc", "xqzext\ndue");
    press(&editor, "reload-and-reapply");
    wait_until("the text to be written", || {
        !banner_revealed(&editor) && matches!(flush_state(&editor), FlushState::Clean)
    });
    assert_eq!(session_text(&editor), "xqzext\ndueabc");
    assert_eq!(buffer_text(&editor), "xqzext\ndueabc");
    assert_eq!(rig.disk_text(), "xqzext\ndueabc");
    drop(editor);
    rig.finish();
}

fn corrupt_the_journal(rig: &Rig) {
    fs::write(rig.journal(), "SEGRETO-7f3a = [").unwrap();
}

/// A book with an unreadable recovery record, after one typed edit, with the
/// banner of the unrecoverable failure up.
fn unrecoverable_banner(rig: &Rig) -> Rc<BookEditor> {
    let editor = rig.editor();
    let focus = focused(&rig.window);
    type_at_end(&editor, "abc");
    corrupt_the_journal(rig);
    editor.pump().request_flush();
    wait_until("the banner", || banner_revealed(&editor));
    assert!(matches!(
        flush_state(&editor),
        FlushState::Failed(StorageFailure::Unrecoverable { .. })
    ));
    assert_eq!(
        read_banner(&editor).actions,
        labels(&[
            BannerAction::CopyAll,
            BannerAction::Reopen,
            BannerAction::ShowDetails
        ])
    );
    assert_eq!(focused(&rig.window), focus, "the banner takes no focus");
    let root = rig.root.path().to_string_lossy().into_owned();
    assert_clean_words(&[&read_banner(&editor).title], &[&root, "abc", "uno"]);
    check_details(rig, &[&root, "abc", "uno"]);
    assert_eq!(buffer_text(&editor), "uno\ndueabc");
    assert_no_automatic_retry(&editor, &rig.journal());
    editor
}

/// FR-65, FR-68: Copy All Text puts the whole manuscript on the clipboard, and
/// a close with the failure up keeps the window, with Cancel as the default;
/// only 'Close Without Saving' drops the book, and it writes nothing.
fn unrecoverable_copy_and_guarded_close() {
    let rig = Rig::new(&["uno", "due"]);
    let editor = unrecoverable_banner(&rig);
    press(&editor, "copy-all");
    let projection = session_text(&editor);
    assert_eq!(projection, "uno\ndueabc");
    assert_eq!(clipboard_text(&editor), projection);

    let paths = [rig.chapter_file(0), rig.chapter_file(1)];
    let files = [fs::read(&paths[0]).unwrap(), fs::read(&paths[1]).unwrap()];
    let dialog = close_and_get_the_guard(&rig);
    press_dialog_button(&dialog, "cancel");
    wait_until("the dialog to close", || {
        rig.window.visible_dialog().is_none()
    });
    assert!(Rc::ptr_eq(&editor, &rig.editor()), "Cancel keeps the book");
    assert_eq!(buffer_text(&editor), projection);
    assert!(banner_revealed(&editor));

    let dialog = close_and_get_the_guard(&rig);
    press_dialog_button(&dialog, "discard");
    wait_until("the book to be dropped", || {
        rig.state.current.borrow().is_none()
    });
    assert_eq!(
        rig.state.stack.visible_child_name().as_deref(),
        Some("library")
    );
    assert_eq!(fs::read(&paths[0]).unwrap(), files[0]);
    assert_eq!(fs::read(&paths[1]).unwrap(), files[1]);
    assert_eq!(
        fs::read_to_string(rig.journal()).unwrap(),
        "SEGRETO-7f3a = ["
    );
    drop(editor);
    rig.window.close();
}

/// FR-65: 'Reopen Book' keeps the banner and the text while recovery still
/// fails; once the fault is fixed it reopens the book on the same id with the
/// text.
fn unrecoverable_reopen_after_the_fault_is_fixed() {
    let rig = Rig::new(&["uno", "due"]);
    let editor = unrecoverable_banner(&rig);

    press(&editor, "reopen");
    run_loop_for(Duration::from_millis(300));
    assert!(
        Rc::ptr_eq(&editor, &rig.editor()),
        "recovery failed: same book"
    );
    assert!(banner_revealed(&editor));
    assert_eq!(buffer_text(&editor), "uno\ndueabc");

    fs::remove_file(rig.journal()).unwrap();
    press(&editor, "reopen");
    wait_until("a new editor", || {
        rig.state
            .current
            .borrow()
            .as_ref()
            .is_some_and(|open| !Rc::ptr_eq(open, &editor))
    });
    let reopened = rig.editor();
    assert_eq!(reopened.id, rig.id);
    assert_eq!(buffer_text(&reopened), "uno\ndueabc");
    assert!(!banner_revealed(&reopened));
    assert_eq!(rig.disk_text(), "uno\ndueabc");
    drop(reopened);
    drop(editor);
    rig.finish();
}

/// FR-68: with nothing to save the close is decided inside the close request
/// itself, where GTK ignores a second `close()`. The window must still go: it
/// stayed on screen with no page and no header bar.
fn one_close_request_closes_a_saved_book() {
    let rig = Rig::new(&["uno"]);
    assert!(matches!(flush_state(&rig.editor()), FlushState::Clean));
    rig.window.close();
    wait_until("the window to close", || !rig.window.is_visible());
    assert!(rig.state.current.borrow().is_none());
}

/// FR-68: with text to save, one request writes it and then closes the window.
fn one_close_request_saves_then_closes() {
    let rig = Rig::new(&["uno"]);
    let editor = rig.editor();
    type_at_end(&editor, "abc");
    drop(editor);
    rig.window.close();
    wait_until("the window to close", || !rig.window.is_visible());
    assert!(rig.state.current.borrow().is_none());
    assert_eq!(rig.disk_text(), "unoabc");
}

/// FR-68: 'Close Without Saving' ends the close request that asked for it.
fn one_close_request_closes_after_the_discard() {
    let rig = Rig::new(&["uno", "due"]);
    let editor = unrecoverable_banner(&rig);
    drop(editor);
    rig.window.close();
    wait_until("the guard dialog", || rig.window.visible_dialog().is_some());
    assert!(rig.window.is_visible(), "the window waits for the answer");
    let dialog = rig
        .window
        .visible_dialog()
        .and_downcast::<adw::AlertDialog>()
        .expect("the guard is an alert dialog");
    press_dialog_button(&dialog, "discard");
    wait_until("the window to close", || !rig.window.is_visible());
    assert!(rig.state.current.borrow().is_none());
}

// ----------------------------------------------------------------------------
// S7: an interrupted save, recovered, with the text kept (fixture build only)
// ----------------------------------------------------------------------------

/// An intent staged by the core fixture helper, with nothing published, is
/// `RecoveryRequired`: the worker replays it, the typed text stays in the page,
/// and 'Try Again' writes that text.
#[cfg(feature = "fixture")]
fn recovery_required_is_recovered_and_the_text_kept() {
    let rig = Rig::new(&[""]);
    let editor = rig.editor();
    let book = rig.state.library.load(rig.id).unwrap();
    stesura_core::storage::stage_pending_text_save(
        &rig.state.library,
        &book,
        rig.chapters[0],
        "Recuperato. 🌱",
    )
    .unwrap();
    type_at_end(&editor, "abc");
    editor.pump().request_flush();
    wait_until("the banner", || banner_revealed(&editor));
    assert!(matches!(
        flush_state(&editor),
        FlushState::Failed(StorageFailure::RecoveryRequired { recovered: true })
    ));
    recovered_banner_then_try_again(&rig, &editor, "abc");
}

/// A save interrupted after its first file was published is
/// `PartiallyPublished`; the same flow follows.
#[cfg(feature = "fixture")]
fn partial_publish_is_recovered_and_the_text_kept() {
    let rig = Rig::new(&["uno", "due"]);
    let editor = rig.editor();
    let before = [
        fs::read_to_string(rig.chapter_file(0)).unwrap(),
        fs::read_to_string(rig.chapter_file(1)).unwrap(),
    ];
    let after = [
        before[0].replace("uno", "Recuperato uno"),
        before[1].replace("due", "Recuperato due"),
    ];
    assert_ne!(before[0], after[0]);
    assert_ne!(before[1], after[1]);
    super::failure::write_text_intents(
        &rig.book_dir(),
        &[
            (rig.chapters[0], &before[0], &after[0]),
            (rig.chapters[1], &before[1], &after[1]),
        ],
    )
    .unwrap();
    // The fault came after the first publish: its file already holds its text.
    fs::write(rig.chapter_file(0), &after[0]).unwrap();
    type_at_end(&editor, "abc");
    editor.pump().request_flush();
    wait_until("the banner", || banner_revealed(&editor));
    assert!(matches!(
        flush_state(&editor),
        FlushState::Failed(StorageFailure::PartiallyPublished { recovered: true })
    ));
    recovered_banner_then_try_again(&rig, &editor, "uno\ndueabc");
}

/// The part of S7 both recoveries share: the banner offers Try Again, the page
/// still holds `text`, and Try Again leaves `text` on disk with no intent.
#[cfg(feature = "fixture")]
fn recovered_banner_then_try_again(rig: &Rig, editor: &Rc<BookEditor>, text: &str) {
    let focus = focused(&rig.window);
    assert_eq!(
        read_banner(editor).actions,
        labels(&[BannerAction::TryAgain, BannerAction::ShowDetails])
    );
    let root = rig.root.path().to_string_lossy().into_owned();
    assert_clean_words(&[&read_banner(editor).title], &[&root, "abc", "Recuperato"]);
    check_details(rig, &[&root, "abc", "Recuperato"]);
    assert_eq!(buffer_text(editor), text);
    assert_eq!(session_text(editor), text);
    press(editor, "try-again");
    wait_until("the banner to go", || {
        !banner_revealed(editor) && matches!(flush_state(editor), FlushState::Clean)
    });
    assert!(!rig.state.library.has_pending_save(rig.id).unwrap());
    assert_eq!(rig.disk_text(), text);
    assert_eq!(buffer_text(editor), text);
    assert_eq!(focused(&rig.window), focus);
    rig.state.shelf.entry.set_text("");
    rig_finish_shared(rig);
}

#[cfg(feature = "fixture")]
fn rig_finish_shared(rig: &Rig) {
    super::return_to_library(&rig.state);
    rig.window.close();
}
