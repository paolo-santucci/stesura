//! Key controller that feeds Enter presses to the gesture.
//!
//! One capture-phase [`gtk::EventControllerKey`] on the page sees every key before the text
//! view's own bindings and input method. An Enter press is classified from the
//! caret's paragraph ([`classify`]) and fed to [`EnterGesture`], which answers
//! what the press must do (M6D-14, FR-38 to FR-41):
//!
//! - `Newline`: the controller lets the key go on, so GTK inserts the line
//!   feed and the edit bridge records it as a typing edit (the first press);
//! - `EndStanza`, `SceneBreak` and `ChapterFromBreak`: the controller calls the
//!   matching session command, hands its report to the [`StepRenderer`] and stops
//!   the key. Each command is one history entry, so each press is one Undo step.
//!
//! Any other key, a mouse press, an edit that did not come from an Enter press
//! and the start of an input-method composition reset the gesture. An Enter
//! pressed during a composition is not counted and is left to the input method
//! (FR-41, EC-36).
//!
//! # Renderer
//!
//! Writing a report to the buffer is `buffer_render::apply`, which is not
//! nameable outside `buffer_render`, so the composition passes the renderer in
//! (the same contract as `edit_actions`): it applies the step's report, puts the
//! caret at `step.caret`, scrolls `step.place` into view and returns `false` when
//! the registry and the buffer disagree. On `false` this module runs
//! `BookEditor::verify_full`, which refills the buffer from the session.
//!
//! # Borrow discipline (M6D-03)
//!
//! The session and the registry are borrowed for one statement at a time; a
//! borrow never lives across a buffer write or a renderer call, because those
//! emit signals that re-enter the edit bridge.
#![allow(dead_code)] // Wired into the project window by the integration task (TASK-39).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use stesura_core::editing_session::{ChangeReport, EditOutcome, HistoryStep, Place, SessionError};
use stesura_core::manuscript::{BlockKind, BlockLayout, Position};

use super::book_editor::BookEditor;
use super::enter_gesture::{route, EnterAction, EnterContext, EnterGesture, EnterRoute};
use super::{error_text, failure_text};

/// Shows a step the session recorded: applies its report to the buffer and
/// registry, places the caret and reveals the place. Returns `false` when the
/// registry and the buffer disagree.
pub(super) type StepRenderer = Rc<dyn Fn(&HistoryStep) -> bool>;

/// The handles of the controllers connected to a page. Dropping them does not
/// disconnect anything: the controllers belong to the view.
pub(super) struct EnterController {
    /// The capture-phase key controller.
    pub(super) key: gtk::EventControllerKey,
    /// The capture-phase mouse press that resets the gesture.
    pub(super) click: gtk::GestureClick,
}

/// What the closures of one page share.
struct Shared {
    gesture: RefCell<EnterGesture>,
    /// True while an input-method composition has a preedit string.
    preedit: Cell<bool>,
    /// True between an Enter press left to GTK and the buffer change it makes.
    own_newline: Cell<bool>,
    render: StepRenderer,
    now: Rc<dyn Fn() -> Duration>,
}

/// Classifies the paragraph that holds the caret at `offset` (a scalar offset
/// in the chapter text) for the gesture.
///
/// A caret on or next to a scene break or a kept block is a plain paragraph
/// context, so the press takes the typing path and the edit bridge decides.
pub(super) fn classify(blocks: &[BlockLayout], offset: usize) -> EnterContext {
    let plain = EnterContext::Paragraph { empty: false };
    // The ranges are ordered and one separator apart, so the first block whose
    // end reaches the offset is the only one that can hold it.
    let Some(index) = blocks.iter().position(|block| offset <= block.range.end) else {
        return plain;
    };
    let block = &blocks[index];
    if offset < block.range.start {
        return plain;
    }
    match block.kind {
        BlockKind::Paragraph(_) if block.range.is_empty() => {
            let after_break = index
                .checked_sub(1)
                .and_then(|before| blocks.get(before))
                .is_some_and(|before| before.kind == BlockKind::SceneBreak);
            if after_break {
                EnterContext::AfterSceneBreak
            } else {
                EnterContext::Paragraph { empty: true }
            }
        }
        BlockKind::StanzaLine { .. } if offset == block.range.end => EnterContext::StanzaLineEnd,
        BlockKind::StanzaLine { .. } => EnterContext::StanzaMidLine,
        BlockKind::Paragraph(_) | BlockKind::SceneBreak | BlockKind::Kept => plain,
    }
}

/// Whether the key is an Enter with no modifier but the lock keys.
pub(super) fn is_enter_press(key: gtk::gdk::Key, state: gtk::gdk::ModifierType) -> bool {
    use gtk::gdk::{Key, ModifierType};
    let enter = matches!(key, Key::Return | Key::KP_Enter | Key::ISO_Enter);
    let held = state
        & (ModifierType::SHIFT_MASK
            | ModifierType::CONTROL_MASK
            | ModifierType::ALT_MASK
            | ModifierType::SUPER_MASK
            | ModifierType::HYPER_MASK
            | ModifierType::META_MASK);
    enter && held.is_empty()
}

/// Connects the controller to the page of `editor`, timing presses with the
/// monotonic clock.
pub(super) fn connect(editor: &Rc<BookEditor>, render: StepRenderer) -> EnterController {
    let start = Instant::now();
    connect_with_clock(editor, render, Rc::new(move || start.elapsed()))
}

/// [`connect`] with the clock given, so a test can move time.
fn connect_with_clock(
    editor: &Rc<BookEditor>,
    render: StepRenderer,
    now: Rc<dyn Fn() -> Duration>,
) -> EnterController {
    let shared = Rc::new(Shared {
        gesture: RefCell::new(EnterGesture::default()),
        preedit: Cell::new(false),
        own_newline: Cell::new(false),
        render,
        now,
    });
    let view = editor.view().clone();

    let key = gtk::EventControllerKey::new();
    key.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(editor);
    let state = shared.clone();
    key.connect_key_pressed(move |_, keyval, _, modifiers| {
        let Some(editor) = weak.upgrade() else {
            return gtk::glib::Propagation::Proceed;
        };
        on_key_pressed(&editor, &state, keyval, modifiers)
    });
    view.add_controller(key.clone());

    // A mouse press moves the caret or starts a selection.
    let click = gtk::GestureClick::new();
    click.set_button(0);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let state = shared.clone();
    click.connect_pressed(move |_, _, _, _| state.gesture.borrow_mut().reset());
    view.add_controller(click.clone());

    // A composition resets the gesture when it starts, and its preedit string
    // routes Enter to the input method while it lasts.
    let state = shared.clone();
    view.connect_local("preedit-changed", false, move |values| {
        let preedit = values
            .get(1)
            .and_then(|value| value.get::<String>().ok())
            .unwrap_or_default();
        state.preedit.set(!preedit.is_empty());
        if !preedit.is_empty() {
            state.gesture.borrow_mut().reset();
        }
        None
    });

    // A buffer change that is neither this module's own line feed nor a write
    // of the renderer comes from another source.
    let weak = Rc::downgrade(editor);
    let state = shared;
    editor.view().buffer().connect_changed(move |_| {
        let Some(editor) = weak.upgrade() else {
            return;
        };
        if editor.applying().get() {
            return;
        }
        if state.own_newline.replace(false) {
            return;
        }
        state.gesture.borrow_mut().reset();
    });

    EnterController { key, click }
}

/// Handles one key press; the result tells the controller chain whether the key
/// is consumed.
fn on_key_pressed(
    editor: &Rc<BookEditor>,
    shared: &Shared,
    keyval: gtk::gdk::Key,
    modifiers: gtk::gdk::ModifierType,
) -> gtk::glib::Propagation {
    use gtk::glib::Propagation::{Proceed, Stop};

    shared.own_newline.set(false);
    if !is_enter_press(keyval, modifiers) {
        shared.gesture.borrow_mut().reset();
        return Proceed;
    }
    if route(shared.preedit.get()) == EnterRoute::PropagateToInputMethod {
        return Proceed;
    }
    // Enter over a selection replaces it: that is typing, not the gesture.
    let buffer = editor.view().buffer();
    if buffer.has_selection() {
        shared.gesture.borrow_mut().reset();
        return Proceed;
    }
    let Some((at, context)) = caret_context(editor) else {
        shared.gesture.borrow_mut().reset();
        return Proceed;
    };
    let now = (shared.now)();
    let action = shared.gesture.borrow_mut().press(at, context, now);
    if action == EnterAction::Newline {
        shared.own_newline.set(true);
        return Proceed;
    }
    if !run_command(editor, &shared.render, action, at) {
        shared.gesture.borrow_mut().reset();
    }
    Stop
}

/// The caret as a position in its chapter, and what surrounds it. `None` when
/// the registry or the session cannot place it; the press then takes the
/// typing path.
fn caret_context(editor: &Rc<BookEditor>) -> Option<(Position, EnterContext)> {
    let offset = usize::try_from(editor.view().buffer().cursor_position()).ok()?;
    // Each borrow ends with its statement.
    let at = editor
        .registry()
        .borrow()
        .tally()
        .spans()
        .position(offset)
        .ok()?;
    let layout = editor
        .session()
        .borrow()
        .manuscript()
        .chapter_layout(at.chapter)
        .ok()?;
    Some((at, classify(&layout.blocks, at.offset)))
}

/// Calls the session command of `action` at `at` and shows its report.
/// Returns `true` when the command changed the book.
fn run_command(
    editor: &Rc<BookEditor>,
    render: &StepRenderer,
    action: EnterAction,
    at: Position,
) -> bool {
    match action {
        EnterAction::Newline => false,
        EnterAction::EndStanza => {
            let outcome = editor.session().borrow_mut().end_stanza(at);
            show_edit(editor, render, outcome)
        }
        EnterAction::SceneBreak => {
            let outcome = editor.session().borrow_mut().insert_scene_break(at);
            show_edit(editor, render, outcome)
        }
        EnterAction::ChapterFromBreak => {
            let result = editor.session().borrow_mut().chapter_from_scene_break(at);
            match result {
                Ok(Some(step)) => {
                    show_step(editor, render, &step);
                    true
                }
                Ok(None) => false,
                Err(SessionError::Rejected(error)) => {
                    (editor.page().toast)(&failure_text::session_error(&SessionError::Rejected(
                        error,
                    )));
                    false
                }
                Err(SessionError::Storage(_)) => {
                    // The barrier failed and nothing changed: the flush state
                    // now carries the failure and the banner shows it.
                    editor.refresh_chrome();
                    editor.pump().rearm();
                    false
                }
            }
        }
    }
}

/// Shows the outcome of a block command, which is a text edit with a caret.
fn show_edit(
    editor: &Rc<BookEditor>,
    render: &StepRenderer,
    outcome: stesura_core::Result<EditOutcome>,
) -> bool {
    match outcome {
        Ok(EditOutcome::Applied { caret, report }) => {
            let place = Place {
                chapter: caret.chapter,
                range: caret.offset..caret.offset,
            };
            show_step(
                editor,
                render,
                &HistoryStep {
                    caret,
                    place,
                    report,
                },
            );
            true
        }
        Ok(EditOutcome::Unchanged | EditOutcome::BoundaryKey(_)) => false,
        Err(error) => {
            (editor.page().toast)(&error_text::message(&error));
            false
        }
    }
}

/// Renders `step`, checks the page against the session and redraws the chrome.
fn show_step(editor: &Rc<BookEditor>, render: &StepRenderer, step: &HistoryStep) {
    let report: &ChangeReport = &step.report;
    if render(step) {
        editor.verify_edit(report);
    } else {
        editor.verify_full();
    }
    editor.refresh_chrome();
    editor.pump().rearm();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::book_editor::Page;
    use crate::ui::book_pane::{BookPane, Callbacks};
    use crate::ui::chapter_heads::ChapterHeads;
    use crate::ui::format_tags::{build_tag_table, TagMetrics};
    use crate::ui::manuscript_view::ManuscriptView;
    use crate::ui::margin_pane::MarginPane;
    use crate::ui::page_theme::PageTheme;
    use crate::ui::project_window::ProjectPage;
    use crate::ui::save_banner::SaveBanner;
    use std::cell::Cell;
    use stesura_core::editing_session::{EditSource, TextEdit};
    use stesura_core::manuscript::ParagraphStyle;
    use stesura_core::storage::Library;
    use uuid::Uuid;

    const BODY: BlockKind = BlockKind::Paragraph(ParagraphStyle::Body);

    fn block(range: std::ops::Range<usize>, kind: BlockKind) -> BlockLayout {
        BlockLayout {
            range,
            kind,
            opens_section: false,
        }
    }

    fn stanza(range: std::ops::Range<usize>) -> BlockLayout {
        block(
            range,
            BlockKind::StanzaLine {
                first: true,
                last: true,
            },
        )
    }

    #[test]
    fn a_filled_paragraph_is_not_empty() {
        let blocks = [block(0..3, BODY)];
        for offset in 0..=3 {
            assert_eq!(
                classify(&blocks, offset),
                EnterContext::Paragraph { empty: false }
            );
        }
    }

    #[test]
    fn an_empty_paragraph_is_empty() {
        // "A", separator, then an empty paragraph at offset 2.
        let blocks = [block(0..1, BODY), block(2..2, BODY)];
        assert_eq!(
            classify(&blocks, 2),
            EnterContext::Paragraph { empty: true }
        );
        assert_eq!(
            classify(&blocks, 1),
            EnterContext::Paragraph { empty: false }
        );
    }

    #[test]
    fn an_empty_paragraph_right_after_a_scene_break_is_after_scene_break() {
        // "A", sep, break (one scalar), sep, empty paragraph.
        let blocks = [
            block(0..1, BODY),
            block(2..3, BlockKind::SceneBreak),
            block(4..4, BODY),
        ];
        assert_eq!(classify(&blocks, 4), EnterContext::AfterSceneBreak);
    }

    #[test]
    fn a_filled_paragraph_after_a_scene_break_is_a_plain_paragraph() {
        let blocks = [block(0..1, BlockKind::SceneBreak), block(2..5, BODY)];
        assert_eq!(
            classify(&blocks, 5),
            EnterContext::Paragraph { empty: false }
        );
    }

    #[test]
    fn the_end_of_a_stanza_line_ends_the_stanza_and_the_rest_splits_it() {
        let blocks = [stanza(0..4), stanza(5..9)];
        assert_eq!(classify(&blocks, 4), EnterContext::StanzaLineEnd);
        assert_eq!(classify(&blocks, 9), EnterContext::StanzaLineEnd);
        assert_eq!(classify(&blocks, 2), EnterContext::StanzaMidLine);
        assert_eq!(classify(&blocks, 0), EnterContext::StanzaMidLine);
        assert_eq!(classify(&blocks, 5), EnterContext::StanzaMidLine);
    }

    #[test]
    fn a_caret_at_an_atom_or_outside_every_block_is_left_to_the_typing_path() {
        let blocks = [
            block(0..1, BlockKind::SceneBreak),
            block(2..3, BlockKind::Kept),
        ];
        assert_eq!(
            classify(&blocks, 0),
            EnterContext::Paragraph { empty: false }
        );
        assert_eq!(
            classify(&blocks, 3),
            EnterContext::Paragraph { empty: false }
        );
        assert_eq!(
            classify(&blocks, 40),
            EnterContext::Paragraph { empty: false }
        );
    }

    #[test]
    fn only_a_plain_return_key_is_an_enter_press() {
        use gtk::gdk::{Key, ModifierType};
        let none = ModifierType::empty();
        assert!(is_enter_press(Key::Return, none));
        assert!(is_enter_press(Key::KP_Enter, none));
        assert!(is_enter_press(Key::ISO_Enter, none));
        assert!(is_enter_press(Key::Return, ModifierType::LOCK_MASK));
        assert!(!is_enter_press(Key::Return, ModifierType::SHIFT_MASK));
        assert!(!is_enter_press(Key::Return, ModifierType::CONTROL_MASK));
        assert!(!is_enter_press(Key::Return, ModifierType::ALT_MASK));
        assert!(!is_enter_press(Key::a, none));
    }

    #[test]
    fn production_source_holds_no_borrow_return() {
        let source = include_str!("enter_controller.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        assert!(!production.contains("-> Ref<"));
        assert!(!production.contains("-> RefMut<"));
    }

    struct Rig {
        editor: Rc<BookEditor>,
        controller: EnterController,
        clock: Rc<Cell<u64>>,
        renders: Rc<Cell<usize>>,
        chapter: Uuid,
        _root: tempfile::TempDir,
    }

    fn page() -> Page {
        let theme = PageTheme::paper();
        let view = ManuscriptView::new();
        let table = build_tag_table(&theme, TagMetrics::new(17.0, 1.0));
        view.set_buffer(Some(&gtk::TextBuffer::new(Some(&table))));
        let banner = SaveBanner::new(|_| {});
        let book_pane = BookPane::new(Callbacks {
            on_activate: Box::new(|_| {}),
            on_move: Box::new(|_, _| {}),
            on_new_chapter: Box::new(|| {}),
        });
        let margin_pane = MarginPane::new();
        let project = ProjectPage::new("Book", &book_pane, &margin_pane, &banner, &view);
        Page {
            project,
            view,
            book_pane,
            margin_pane,
            banner,
            toast: Rc::new(|_| {}),
        }
    }

    /// Opens an editor on a book with one empty chapter, connects the
    /// controller on a manual clock and installs [installs_bridge_stand_in].
    fn rig() -> Rig {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        let book = library.create("Book", "en-US").unwrap();
        let chapter = book.manifest.chapters[0].id;
        let page = page();
        let theme = PageTheme::paper();
        let heads = ChapterHeads::new(page.view.upcast_ref::<gtk::TextView>(), &theme);
        let editor = BookEditor::open(library, book.manifest.book.id, page, heads).unwrap();
        let clock = Rc::new(Cell::new(0_u64));
        let ticks = clock.clone();
        let renders = Rc::new(Cell::new(0_usize));
        let counted = renders.clone();
        let weak = Rc::downgrade(&editor);
        // The real renderer is buffer_render::apply, which only buffer_render
        // can name; this one refills the buffer from the session and puts the
        // caret where the step says, which is what a renderer must leave.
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
        let controller = connect_with_clock(
            &editor,
            render,
            Rc::new(move || Duration::from_millis(ticks.get())),
        );
        installs_bridge_stand_in(&editor);
        Rig {
            editor,
            controller,
            clock,
            renders,
            chapter,
            _root: root,
        }
    }

    /// Stands in for the edit bridge of TASK-34, which is wired in parallel:
    /// a typed insertion is recorded in the session first and followed by the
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

    fn buffer_text(editor: &BookEditor) -> String {
        let buffer = editor.view().buffer();
        buffer
            .slice(&buffer.start_iter(), &buffer.end_iter(), true)
            .to_string()
    }

    fn projection(editor: &BookEditor) -> String {
        editor.session().borrow().manuscript().project().text
    }

    fn chapter_count(editor: &BookEditor) -> usize {
        editor.session().borrow().manuscript().chapters().len()
    }

    /// One key press as the text view sees it: the capture controller gets it
    /// first and, unless it stops the key, the view types the key's text.
    fn press(rig: &Rig, key: gtk::gdk::Key, typed: &str) -> bool {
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

    fn enter(rig: &Rig) -> bool {
        press(rig, gtk::gdk::Key::Return, "\n")
    }

    fn typed(rig: &Rig, key: gtk::gdk::Key, text: &str) {
        assert!(!press(rig, key, text), "a letter is never stopped");
    }

    /// The GTK half in one test function; GTK initialises on one thread only,
    /// so it runs alone: `xvfb-run -a dbus-run-session -- cargo test --locked -p stesura ui::enter_controller -- --ignored`.
    /// A host without a display skips it.
    #[test]
    #[ignore = "initialises GTK on its own thread; run alone under xvfb-run with --ignored"]
    fn enter_presses_walk_paragraph_scene_break_chapter_through_key_events() {
        if adw::init().is_err() {
            eprintln!("no display: the GTK half of the Enter controller test is skipped");
            return;
        }

        // S5: A, Enter, Enter, Enter.
        let rig = rig();
        typed(&rig, gtk::gdk::Key::A, "A");
        assert!(!enter(&rig), "the first Enter is GTK's own line feed");
        assert_eq!(projection(&rig.editor), "A\n");
        assert!(enter(&rig), "the second Enter is handled by the controller");
        assert_eq!(buffer_text(&rig.editor), "A\n\u{FFFC}\n");
        assert_eq!(projection(&rig.editor), buffer_text(&rig.editor));
        assert_eq!(chapter_count(&rig.editor), 1);
        assert!(enter(&rig), "the third Enter is handled by the controller");
        assert_eq!(rig.renders.get(), 2, "one render per handled press");
        assert_eq!(chapter_count(&rig.editor), 2);
        assert_eq!(buffer_text(&rig.editor), projection(&rig.editor));
        assert_eq!(projection(&rig.editor), "A\n");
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
        let rig = self::rig();
        typed(&rig, gtk::gdk::Key::A, "A");
        assert!(!enter(&rig));
        typed(&rig, gtk::gdk::Key::B, "B");
        assert!(!enter(&rig));
        assert_eq!(projection(&rig.editor), "A\nB\n");
        assert_eq!(chapter_count(&rig.editor), 1);

        // A pause beyond the grouping gap resets the count.
        let rig = self::rig();
        typed(&rig, gtk::gdk::Key::A, "A");
        assert!(!enter(&rig));
        rig.clock.set(2000);
        assert!(!enter(&rig));
        assert_eq!(projection(&rig.editor), "A\n\n");
        assert_eq!(chapter_count(&rig.editor), 1);

        // A mouse press moves the caret: the count resets.
        let rig = self::rig();
        typed(&rig, gtk::gdk::Key::A, "A");
        assert!(!enter(&rig));
        rig.controller
            .click
            .emit_by_name::<()>("pressed", &[&1_i32, &0.0_f64, &0.0_f64]);
        assert!(!enter(&rig));
        assert_eq!(projection(&rig.editor), "A\n\n");

        // An edit from another source (a paste of a line feed or an input
        // method commit, here a programmatic insertion) resets the count.
        let rig = self::rig();
        typed(&rig, gtk::gdk::Key::A, "A");
        assert!(!enter(&rig));
        rig.editor
            .view()
            .buffer()
            .insert_interactive_at_cursor("\n", true);
        assert!(!enter(&rig), "the count was reset, so this is a line feed");
        assert_eq!(projection(&rig.editor), "A\n\n\n");
        assert_eq!(chapter_count(&rig.editor), 1);

        // Enter during a preedit goes to the input method and counts nothing;
        // the Enter after the composition ended is the first of a new count.
        let rig = self::rig();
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
        assert_eq!(projection(&rig.editor), "A\n\n");
        assert_eq!(chapter_count(&rig.editor), 1);
        assert!(enter(&rig), "the second Enter after it is a scene break");
        assert_eq!(chapter_count(&rig.editor), 1);
        assert!(buffer_text(&rig.editor).contains('\u{FFFC}'));
    }
}
