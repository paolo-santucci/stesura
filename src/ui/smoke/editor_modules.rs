//! GTK scenarios of the editor modules: the book editor, the edit actions, the
//! chapter actions, the Enter controller and the edit bridge.
//!
//! Each of these modules had one unit test that needs a display and GTK on its
//! own thread, which the shared test run cannot give, so the tests were
//! `#[ignore]`d. They run here, in the one process that owns GTK. A failed
//! assertion panics, so `--smoke` fails; nothing is printed, which keeps the
//! golden output as it is.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::gio;
use stesura_core::editing_session::{
    EditOutcome, EditSource, EditingSession, StorageFailure, StructuralRequest, TextEdit,
};
use stesura_core::manuscript::{Mark, MarkRun, MarkSet, Position};
use stesura_core::storage::Library;
use uuid::Uuid;

use crate::ui::book_editor::{BookEditor, Page};
use crate::ui::book_page;
use crate::ui::book_pane::Callbacks;
use crate::ui::chapter_actions::{ChapterActions, ChapterCommand};
use crate::ui::chapter_heads::ChapterHeads;
use crate::ui::edit_actions::{EditActions, StepRenderer};
use crate::ui::edit_bridge::{self, EditBridge};
use crate::ui::enter_controller::{self, EnterController};
use crate::ui::format_tags::BOLD;
use crate::ui::undo_toast::UndoToast;

/// Runs every scenario of this module, one after the other.
pub(super) fn run_all() {
    book_editor_opens_verifies_recovers_and_closes();
    edit_actions_undo_redo_and_format();
    chapter_actions_delete_toast();
    enter_presses_walk_paragraph_scene_break_chapter();
    edit_bridge_follows_real_buffer_signals();
}

/// A page whose toasts are counted, ready for `BookEditor::open`.
struct PageRig {
    page: Page,
    heads: ChapterHeads,
    toasts: Rc<Cell<usize>>,
}

fn page_rig() -> PageRig {
    let toasts = Rc::new(Cell::new(0));
    let counter = toasts.clone();
    let (page, heads) = book_page::build(
        Callbacks {
            on_activate: Box::new(|_| {}),
            on_move: Box::new(|_, _| {}),
            on_note: Box::new(|_, _| {}),
            on_new_chapter: Box::new(|| {}),
        },
        |_| {},
        Rc::new(move |_| counter.set(counter.get() + 1)),
    );
    PageRig {
        page,
        heads,
        toasts,
    }
}

/// A library in a temporary directory holding one book.
struct Fixture {
    _root: tempfile::TempDir,
    library: Library,
    id: Uuid,
    chapters: Vec<Uuid>,
}

/// A book with one chapter per entry of `texts`.
fn book(texts: &[&str]) -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut opened = library.create("Book", "it-IT").unwrap();
    let first = opened.manifest.chapters[0].id;
    library.save_chapter(&mut opened, first, texts[0]).unwrap();
    for text in &texts[1..] {
        library.append_chapter(&mut opened, None, text).unwrap();
    }
    Fixture {
        chapters: opened.manifest.chapters.iter().map(|c| c.id).collect(),
        id: opened.manifest.book.id,
        library,
        _root: root,
    }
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

/// Types `text` at `at` through the session, as one typing edit.
fn type_in_session(session: &mut EditingSession, at: Position, text: &str) {
    let outcome = session
        .replace(TextEdit {
            start: at,
            end: at,
            text,
            source: EditSource::Typing,
        })
        .expect("the edit applies");
    assert!(matches!(outcome, EditOutcome::Applied { .. }));
}

/// S1: open three chapters; session, registry and buffer agree. A drifting
/// buffer is refilled with a toast. A clean editor closes; a failing flush
/// blocks the close and leaves the editor usable.
fn book_editor_opens_verifies_recovers_and_closes() {
    let fixture = {
        let fixture = book(&["uno due tre", "", "quattro \u{1F331}"]);
        assert_eq!(fixture.chapters.len(), 3);
        fixture
    };
    let rig = page_rig();
    let toasts = rig.toasts.clone();
    let editor = BookEditor::open(fixture.library.clone(), fixture.id, rig.page, rig.heads)
        .expect("the book opens");
    assert_eq!(editor.id, fixture.id);
    let projection = session_text(&editor);
    assert_eq!(buffer_text(&editor), projection);
    assert!(editor.verify_full());
    assert_eq!(editor.stats().snapshot().full_compares, 1);
    assert_eq!(editor.stats().snapshot().refills, 0);
    assert_eq!(toasts.get(), 0);
    assert!(!editor.applying().get());

    // A buffer that drifts from the session is refilled, with a toast.
    let buffer = editor.view().buffer();
    let mut at = buffer.start_iter();
    buffer.insert(&mut at, "drift");
    assert!(!editor.verify_full());
    assert_eq!(buffer_text(&editor), projection);
    assert_eq!(editor.stats().snapshot().refills, 1);
    assert_eq!(toasts.get(), 1);
    assert!(editor.verify_full(), "the refilled buffer is consistent");

    // A clean editor closes.
    let Ok(()) = editor.close() else {
        panic!("a clean editor must close");
    };

    // A failing flush blocks the close and leaves the editor usable.
    let fixture = book(&["uno due tre", "", "quattro \u{1F331}"]);
    let rig = page_rig();
    let editor = BookEditor::open(fixture.library.clone(), fixture.id, rig.page, rig.heads)
        .expect("the book opens");
    let at = Position {
        chapter: fixture.chapters[1],
        offset: 0,
    };
    let outcome = editor
        .session()
        .borrow_mut()
        .replace(TextEdit {
            start: at,
            end: at,
            text: "nuovo",
            source: EditSource::Typing,
        })
        .expect("the edit applies");
    assert!(matches!(outcome, EditOutcome::Applied { .. }));
    // The file changes under the session: the next flush is an external change.
    let mut other = fixture.library.load(fixture.id).unwrap();
    fixture
        .library
        .save_chapter(&mut other, fixture.chapters[0], "altrove")
        .unwrap();

    let Err(blocked) = editor.close() else {
        panic!("a failing flush must block the close");
    };
    assert!(matches!(blocked.failure, StorageFailure::ExternalChange));
    let editor = blocked.editor;
    assert!(session_text(&editor).contains("nuovo"));
    // The closing compare found the buffer behind the session and refilled it.
    assert_eq!(editor.stats().snapshot().refills, 1);
    assert!(buffer_text(&editor).contains("nuovo"));
    assert!(editor.verify_full());
    assert_eq!(buffer_text(&editor), session_text(&editor));
}

/// S2 and S5: Undo, Redo and the marks through the window's action map. The
/// renderer is a recording stand-in that reports a mismatch, so every step also
/// exercises the refill path.
fn edit_actions_undo_redo_and_format() {
    let fixture = book(&[""]);
    let chapter = fixture.chapters[0];
    let rig = page_rig();
    let editor = BookEditor::open(fixture.library.clone(), fixture.id, rig.page, rig.heads)
        .expect("the book opens");

    let rendered = Rc::new(Cell::new(0usize));
    let counter = rendered.clone();
    let render: StepRenderer = Rc::new(move |_| {
        counter.set(counter.get() + 1);
        false
    });
    let group = gio::SimpleActionGroup::new();
    let actions = EditActions::install(&editor, &group, render);

    // The capture binding: Ctrl+Z and Shift+Ctrl+Z on the page.
    assert_eq!(actions.capture_shortcut_count(), 2);
    assert_eq!(editor.view().capture_shortcuts().n_items(), 2);
    // A fresh book: Undo and Redo are insensitive, the formats are not.
    assert!(!group.is_action_enabled("undo"));
    assert!(!group.is_action_enabled("redo"));
    assert!(group.is_action_enabled("bold"));

    // S2: type "ab", Undo empties both, Redo restores both.
    {
        let mut session = editor.session().borrow_mut();
        let len = session.manuscript().chapter_len(chapter).unwrap();
        type_in_session(
            &mut session,
            Position {
                chapter,
                offset: len,
            },
            "ab",
        );
        session.close_group();
    }
    assert!(!editor.verify_full(), "the stand-in refills the buffer");
    actions.refresh_sensitivity();
    assert!(group.is_action_enabled("undo"));
    group.activate_action("undo", None);
    assert_eq!(session_text(&editor), "");
    assert_eq!(buffer_text(&editor), "");
    assert_eq!(rendered.get(), 1);
    assert!(!group.is_action_enabled("undo"));
    assert!(group.is_action_enabled("redo"));
    group.activate_action("redo", None);
    assert_eq!(session_text(&editor), "ab");
    assert_eq!(buffer_text(&editor), "ab");
    assert!(!group.is_action_enabled("redo"));

    // S5: Ctrl+B with no selection leaves the history unchanged.
    let marks_of = |editor: &BookEditor| -> Vec<MarkRun> {
        editor
            .session()
            .borrow()
            .manuscript()
            .chapter_layout(chapter)
            .unwrap()
            .marks
    };
    let buffer = editor.view().buffer();
    buffer.place_cursor(&buffer.iter_at_offset(1));
    group.activate_action("bold", None);
    assert!(marks_of(&editor).is_empty());
    // Select "ab" and bold it: one mark, same text, tagged in the buffer.
    buffer.select_range(&buffer.iter_at_offset(0), &buffer.iter_at_offset(2));
    group.activate_action("bold", None);
    assert_eq!(
        marks_of(&editor),
        vec![MarkRun {
            range: 0..2,
            marks: MarkSet::of(&[Mark::Strong]),
        }]
    );
    assert_eq!(buffer_text(&editor), "ab");
    let bold = buffer
        .tag_table()
        .lookup(BOLD)
        .expect("the bold tag exists");
    assert!(buffer.iter_at_offset(0).has_tag(&bold));
    assert!(buffer.iter_at_offset(1).has_tag(&bold));
    assert!(!buffer.iter_at_offset(2).has_tag(&bold));
    // Three refills so far: the stand-in typing, and the Undo and the Redo,
    // whose stand-in renderer reports a mismatch. Bold added none.
    assert_eq!(editor.stats().snapshot().refills, 3);

    // One Undo removes the mark (the empty-selection press made no entry).
    group.activate_action("undo", None);
    assert!(marks_of(&editor).is_empty());
    assert_eq!(buffer_text(&editor), "ab");
    group.activate_action("redo", None);
    assert_eq!(marks_of(&editor).len(), 1);

    // Close and reopen shows the mark.
    let Ok(()) = editor.close() else {
        panic!("a clean editor must close");
    };
    let reopened = EditingSession::open(fixture.library.clone(), fixture.id).unwrap();
    let marks = reopened.manuscript().chapter_layout(chapter).unwrap().marks;
    assert_eq!(marks.len(), 1);
}

/// FR-34: Delete shows a toast whose Undo restores the chapter, and typing
/// dismisses the toast.
fn chapter_actions_delete_toast() {
    let fixture = book(&["uno", "due"]);
    let rig = page_rig();
    let editor = BookEditor::open(fixture.library.clone(), fixture.id, rig.page, rig.heads)
        .expect("the book opens");

    let group = gio::SimpleActionGroup::new();
    let presented = Rc::new(Cell::new(0));
    let counter = presented.clone();
    let weak = Rc::downgrade(&editor);
    let render: StepRenderer = Rc::new(move |step| {
        weak.upgrade()
            .is_some_and(|editor| crate::ui::step_render::render(&editor, step))
    });
    let toast = UndoToast::new(Rc::new(move |_| counter.set(counter.get() + 1)));
    let _edits = EditActions::install(&editor, &group, render.clone());
    let actions = ChapterActions::install(&group, &editor, toast.clone(), render);
    let enabled = |name: &str| group.lookup_action(name).unwrap().is_enabled();
    // The caret starts in chapter 1 of 2: no move up, no merge.
    assert!(!enabled("move-chapter-up") && enabled("move-chapter-down"));
    assert!(!enabled("merge-previous") && enabled("delete-chapter"));

    // Delete chapter 1: the text follows, the toast waits, one entry exists.
    actions.run(ChapterCommand::Delete);
    assert_eq!(session_text(&editor), "due");
    assert_eq!(buffer_text(&editor), "due");
    assert_eq!(presented.get(), 1);
    assert!(toast.is_waiting());
    assert!(!enabled("delete-chapter"), "the only chapter left");

    // The toast's Undo restores the chapter and ends the toast.
    group.activate_action("undo", None);
    assert_eq!(buffer_text(&editor), "uno\ndue");
    assert!(!toast.is_waiting());
    assert!(editor.verify_full());

    // Typing after a delete dismisses the toast, so Undo cannot revert it.
    actions.run(ChapterCommand::Delete);
    assert!(toast.is_waiting());
    let buffer = editor.view().buffer();
    let mut at = buffer.end_iter();
    buffer.insert(&mut at, "!");
    assert!(!toast.is_waiting());
}

/// An editor on a book with one empty chapter, the Enter controller on a
/// manual clock and a bridge stand-in.
struct EnterRig {
    editor: Rc<BookEditor>,
    controller: EnterController,
    clock: Rc<Cell<u64>>,
    renders: Rc<Cell<usize>>,
    chapter: Uuid,
    _root: tempfile::TempDir,
}

fn enter_rig() -> EnterRig {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let book = library.create("Book", "en-US").unwrap();
    let chapter = book.manifest.chapters[0].id;
    let rig = page_rig();
    let editor = BookEditor::open(library, book.manifest.book.id, rig.page, rig.heads).unwrap();
    let clock = Rc::new(Cell::new(0_u64));
    let ticks = clock.clone();
    let renders = Rc::new(Cell::new(0_usize));
    let counted = renders.clone();
    let weak = Rc::downgrade(&editor);
    // This renderer refills the buffer from the session and puts the caret where
    // the step says, which is what a renderer must leave.
    let render: StepRenderer = Rc::new(move |step| {
        counted.set(counted.get() + 1);
        let Some(editor) = weak.upgrade() else {
            return false;
        };
        editor.verify_full();
        let offset = editor
            .session()
            .borrow()
            .manuscript()
            .project()
            .offset(step.caret)
            .unwrap();
        let buffer = editor.view().buffer();
        buffer.place_cursor(&buffer.iter_at_offset(i32::try_from(offset).unwrap()));
        true
    });
    let controller = enter_controller::connect_with_clock(
        &editor,
        render,
        Rc::new(move || Duration::from_millis(ticks.get())),
    );
    installs_bridge_stand_in(&editor);
    EnterRig {
        editor,
        controller,
        clock,
        renders,
        chapter,
        _root: root,
    }
}

/// Records a typed insertion in the session first and follows it in the
/// registry, as the bridge does, and GTK then applies it to the buffer.
fn installs_bridge_stand_in(editor: &Rc<BookEditor>) {
    let weak = Rc::downgrade(editor);
    editor
        .view()
        .buffer()
        .connect_insert_text(move |_, iter, text| {
            let Some(editor) = weak.upgrade() else {
                return;
            };
            if editor.applying().get() {
                return;
            }
            let offset = usize::try_from(iter.offset()).unwrap();
            let at = editor
                .registry()
                .borrow()
                .tally()
                .spans()
                .position(offset)
                .unwrap();
            let outcome = editor
                .session()
                .borrow_mut()
                .replace(TextEdit {
                    start: at,
                    end: at,
                    text,
                    source: EditSource::Typing,
                })
                .unwrap();
            let EditOutcome::Applied { report, .. } = outcome else {
                panic!("a typed insertion is applied");
            };
            let session = editor.session().borrow();
            editor
                .registry()
                .borrow_mut()
                .apply_report(session.manuscript(), &report)
                .unwrap();
        });
}

fn chapter_count(editor: &BookEditor) -> usize {
    editor.session().borrow().manuscript().chapters().len()
}

/// One key press as the text view sees it: the capture controller gets it
/// first and, unless it stops the key, the view types the key's text.
fn press(rig: &EnterRig, key: gtk::gdk::Key, typed: &str) -> bool {
    use gtk::glib::translate::IntoGlib;
    let handled = rig.controller.key.emit_by_name::<bool>(
        "key-pressed",
        &[&key.into_glib(), &0_u32, &gtk::gdk::ModifierType::empty()],
    );
    if !handled && !typed.is_empty() {
        let buffer = rig.editor.view().buffer();
        buffer.insert_interactive_at_cursor(typed, true);
    }
    handled
}

fn enter(rig: &EnterRig) -> bool {
    press(rig, gtk::gdk::Key::Return, "\n")
}

fn typed(rig: &EnterRig, key: gtk::gdk::Key, text: &str) {
    assert!(!press(rig, key, text), "a letter is never stopped");
}

/// S5: the Enter presses walk paragraph, scene break and chapter through key events.
fn enter_presses_walk_paragraph_scene_break_chapter() {
    // A, Enter, Enter, Enter.
    let rig = enter_rig();
    typed(&rig, gtk::gdk::Key::A, "A");
    assert!(!enter(&rig), "the first Enter is GTK's own line feed");
    assert_eq!(session_text(&rig.editor), "A\n");
    assert!(enter(&rig), "the second Enter is handled by the controller");
    assert_eq!(buffer_text(&rig.editor), "A\n\u{FFFC}\n");
    assert_eq!(session_text(&rig.editor), buffer_text(&rig.editor));
    assert_eq!(chapter_count(&rig.editor), 1);
    assert!(enter(&rig), "the third Enter is handled by the controller");
    assert_eq!(rig.renders.get(), 2, "one render per handled press");
    assert_eq!(chapter_count(&rig.editor), 2);
    assert_eq!(buffer_text(&rig.editor), session_text(&rig.editor));
    assert_eq!(session_text(&rig.editor), "A\n");
    assert!(
        rig.editor.verify_full(),
        "buffer, registry and session agree"
    );

    // Each press is one Undo step: three Undos return to "A" in one chapter.
    let mut session = rig.editor.session().borrow_mut();
    for _ in 0..3 {
        session.undo().expect("undo").expect("a step to undo");
    }
    assert_eq!(session.manuscript().chapters().len(), 1);
    assert_eq!(session.manuscript().project().text, "A");
    drop(session);
    let first = rig.chapter;
    assert!(rig
        .editor
        .session()
        .borrow()
        .manuscript()
        .chapters()
        .iter()
        .any(|chapter| chapter.id() == first));

    // Typing between the presses resets the count.
    let rig = enter_rig();
    typed(&rig, gtk::gdk::Key::A, "A");
    assert!(!enter(&rig));
    typed(&rig, gtk::gdk::Key::B, "B");
    assert!(!enter(&rig));
    assert_eq!(session_text(&rig.editor), "A\nB\n");
    assert_eq!(chapter_count(&rig.editor), 1);

    // A pause beyond the grouping gap resets the count.
    let rig = enter_rig();
    typed(&rig, gtk::gdk::Key::A, "A");
    assert!(!enter(&rig));
    rig.clock.set(2000);
    assert!(!enter(&rig));
    assert_eq!(session_text(&rig.editor), "A\n\n");
    assert_eq!(chapter_count(&rig.editor), 1);

    // A mouse press moves the caret: the count resets.
    let rig = enter_rig();
    typed(&rig, gtk::gdk::Key::A, "A");
    assert!(!enter(&rig));
    rig.controller
        .click
        .emit_by_name::<()>("pressed", &[&1_i32, &0.0_f64, &0.0_f64]);
    assert!(!enter(&rig));
    assert_eq!(session_text(&rig.editor), "A\n\n");

    // An edit from another source (a paste of a line feed or an input method
    // commit, here a programmatic insertion) resets the count.
    let rig = enter_rig();
    typed(&rig, gtk::gdk::Key::A, "A");
    assert!(!enter(&rig));
    rig.editor
        .view()
        .buffer()
        .insert_interactive_at_cursor("\n", true);
    assert!(!enter(&rig), "the count was reset, so this is a line feed");
    assert_eq!(session_text(&rig.editor), "A\n\n\n");
    assert_eq!(chapter_count(&rig.editor), 1);

    // Enter during a preedit goes to the input method and counts nothing; the
    // Enter after the composition ended is the first of a new count.
    let rig = enter_rig();
    let view = rig.editor.view().clone();
    typed(&rig, gtk::gdk::Key::A, "A");
    assert!(!enter(&rig));
    view.emit_by_name::<()>("preedit-changed", &[&"x"]);
    assert!(
        !press(&rig, gtk::gdk::Key::Return, ""),
        "the key goes on to the input method"
    );
    view.emit_by_name::<()>("preedit-changed", &[&""]);
    assert!(
        !enter(&rig),
        "the first Enter of a new count is a line feed"
    );
    assert_eq!(session_text(&rig.editor), "A\n\n");
    assert_eq!(chapter_count(&rig.editor), 1);
    assert!(enter(&rig), "the second Enter after it is a scene break");
    assert_eq!(chapter_count(&rig.editor), 1);
    assert!(buffer_text(&rig.editor).contains('\u{FFFC}'));
}

/// Three chapters "ab", "" and "cd" (the buffer holds "ab\n\ncd") with the edit
/// bridge connected.
struct Opened {
    _root: tempfile::TempDir,
    editor: Rc<BookEditor>,
    bridge: Rc<EditBridge>,
    toasts: Rc<Cell<usize>>,
    chapters: Vec<Uuid>,
}

fn opened() -> Opened {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let mut book = library.create("Book", "it-IT").unwrap();
    let first = book.manifest.chapters[0].id;
    library.save_chapter(&mut book, first, "ab").unwrap();
    library.append_chapter(&mut book, None, "").unwrap();
    library.append_chapter(&mut book, None, "cd").unwrap();
    let chapters = book.manifest.chapters.iter().map(|c| c.id).collect();
    let rig = page_rig();
    let toasts = rig.toasts.clone();
    let editor = BookEditor::open(library, book.manifest.book.id, rig.page, rig.heads)
        .expect("the book opens");
    let bridge = edit_bridge::connect(&editor, &editor.view().buffer());
    Opened {
        _root: root,
        editor,
        bridge,
        toasts,
        chapters,
    }
}

/// Typing as the view does it: one user action around the edit.
fn type_in_buffer(editor: &BookEditor, offset: i32, text: &str) {
    let buffer = editor.view().buffer();
    buffer.begin_user_action();
    let mut at = buffer.iter_at_offset(offset);
    buffer.insert(&mut at, text);
    buffer.end_user_action();
}

fn delete_range(editor: &BookEditor, start: i32, end: i32) {
    let buffer = editor.view().buffer();
    buffer.begin_user_action();
    let mut from = buffer.iter_at_offset(start);
    let mut to = buffer.iter_at_offset(end);
    buffer.delete(&mut from, &mut to);
    buffer.end_user_action();
}

/// Runs the idle callbacks the bridge queued.
fn drain_idle() {
    let context = gtk::glib::MainContext::default();
    while context.iteration(false) {}
}

fn manifest_chapter_count(editor: &BookEditor) -> usize {
    editor.session().borrow().manifest().chapters.len()
}

fn undo(editor: &BookEditor) -> bool {
    let step = editor.session().borrow_mut().undo().expect("undo");
    step.is_some()
}

/// S3: the bridge follows real buffer signals.
fn edit_bridge_follows_real_buffer_signals() {
    // Typing in chapter 3 at offset 1 is one history entry and the texts agree.
    let book = opened();
    type_in_buffer(&book.editor, 5, "a");
    drain_idle();
    assert_eq!(buffer_text(&book.editor), "ab\n\nca".to_owned() + "d");
    assert_eq!(buffer_text(&book.editor), session_text(&book.editor));
    assert_eq!(book.bridge.session_calls(), 1);
    assert!(undo(&book.editor));
    assert!(!undo(&book.editor), "typing made exactly one entry");

    // Edits made by the renderer itself never reach the session.
    let book = opened();
    let before = book.bridge.session_calls();
    let buffer = book.editor.view().buffer();
    book.editor.applying().set(true);
    let mut at = buffer.iter_at_offset(0);
    buffer.insert(&mut at, "zz");
    let mut from = buffer.iter_at_offset(0);
    let mut to = buffer.iter_at_offset(2);
    buffer.delete(&mut from, &mut to);
    book.editor.applying().set(false);
    assert_eq!(book.bridge.session_calls(), before);
    assert_eq!(buffer_text(&book.editor), session_text(&book.editor));

    // Select all and delete across three chapters: three empty chapters.
    let book = opened();
    delete_range(&book.editor, 0, 6);
    drain_idle();
    assert_eq!(manifest_chapter_count(&book.editor), 3);
    assert_eq!(buffer_text(&book.editor), "\n\n");
    assert_eq!(buffer_text(&book.editor), session_text(&book.editor));
    assert_eq!(book.editor.stats().snapshot().refills, 0);
    assert!(undo(&book.editor));
    assert_eq!(session_text(&book.editor), "ab\n\ncd");
    assert!(!undo(&book.editor));

    // Backspace at the start of an untitled chapter joins it, in one entry.
    let book = opened();
    delete_range(&book.editor, 2, 3);
    drain_idle();
    assert_eq!(manifest_chapter_count(&book.editor), 2);
    assert_eq!(buffer_text(&book.editor), session_text(&book.editor));
    assert!(undo(&book.editor));
    assert_eq!(manifest_chapter_count(&book.editor), 3);
    assert!(!undo(&book.editor));

    // In a titled chapter the join is refused and nothing changes.
    let book = opened();
    let outcome = book
        .editor
        .session()
        .borrow_mut()
        .execute(StructuralRequest::Rename {
            chapter: book.chapters[1],
            title: Some("Titolo".to_owned()),
        });
    assert!(outcome.is_ok());
    let refused_before = book.toasts.get();
    delete_range(&book.editor, 2, 3);
    drain_idle();
    assert_eq!(manifest_chapter_count(&book.editor), 3);
    assert_eq!(buffer_text(&book.editor), "ab\n\ncd");
    assert_eq!(book.toasts.get(), refused_before + 1);

    // A paste with CRLF is sanitised and goes through the session first.
    let book = opened();
    let buffer = book.editor.view().buffer();
    buffer.place_cursor(&buffer.iter_at_offset(1));
    book.bridge.paste_selection("x\r\ny\u{0}");
    assert_eq!(buffer_text(&book.editor), "ax\nyb\n\ncd");
    assert_eq!(buffer_text(&book.editor), session_text(&book.editor));
    // The same text arriving as a bare insert is replayed after the emission.
    type_in_buffer(&book.editor, 0, "p\rq");
    drain_idle();
    assert_eq!(buffer_text(&book.editor), "p\nqax\nyb\n\ncd");
    assert_eq!(buffer_text(&book.editor), session_text(&book.editor));
    assert_eq!(book.editor.stats().snapshot().refills, 0);
}
