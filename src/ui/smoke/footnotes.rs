//! Smoke scenarios of the footnotes (NOT-03, NOT-05), driven through the real window.
//!
//! The book shows its footnotes in every build; the scenarios of the commands and of
//! the pages run in the builds that have those modules. Nothing is printed, so the
//! golden output of every build stays that of the shell; a failed check panics.

use std::rc::Rc;

use adw::prelude::*;
use stesura_core::manuscript::{FootnoteWords, Position};
use uuid::Uuid;

use super::author_tools::reopened;
use super::continuous_editor::{
    act, assert_agree, assert_no_toolkit_warnings, backspace, buffer_text, commit, cut, end_group,
    place_caret, run_loop_for, select, settle, wait_until, Rig,
};
use crate::ui::book_editor::BookEditor;
use crate::ui::manuscript_view::EndSpace;
use crate::ui::step_render;

/// What a footnote is in the buffer.
const MARK: char = '\u{FFFC}';

/// Runs the scenarios.
///
/// # Panics
/// On the first failed check, and when GTK logged a warning.
pub(super) fn run_all() {
    let app = adw::Application::builder()
        .application_id("io.github.paolo_santucci.Stesura.SmokeFootnotes")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk::gio::Cancellable>)
        .expect("the smoke application registers");
    shown_and_kept_without_the_module(&app);
    #[cfg(feature = "footnotes")]
    module::run(&app);
    #[cfg(all(feature = "footnotes", feature = "page-views"))]
    pages::run(&app);
    assert_no_toolkit_warnings();
}

/// Puts a footnote with `words` at `offset` of `chapter`.
pub(super) fn add(editor: &Rc<BookEditor>, chapter: Uuid, offset: usize, words: &str) {
    let at = Position { chapter, offset };
    let outcomes = {
        let mut session = editor.session().borrow_mut();
        let inserted = session.insert_footnote(at).expect("a place for it");
        let words = FootnoteWords::plain(words);
        [
            inserted,
            session.set_footnote(at, &words).expect("its words"),
        ]
    };
    for outcome in outcomes {
        step_render::present_edit(editor, outcome);
    }
    end_group(editor);
}

/// The number and the words of every footnote of the book.
fn footnotes(editor: &BookEditor) -> Vec<(usize, String)> {
    let session = editor.session().borrow();
    let footnotes = session.manuscript().footnotes().into_iter();
    footnotes
        .map(|own| (own.number, own.words.text()))
        .collect()
}

/// The labels of the marks in the text, in order.
fn numerals(editor: &BookEditor) -> Vec<String> {
    let buffer = editor.view().buffer();
    let marks = (0..buffer.char_count())
        .filter_map(|offset| buffer.iter_at_offset(offset).child_anchor())
        .flat_map(|anchor| anchor.widgets())
        .filter_map(|widget| widget.downcast::<gtk::Button>().ok());
    marks
        .filter(|mark| mark.has_css_class("page-footnote"))
        .map(|mark| mark.label().unwrap_or_default().into())
        .collect()
}

/// The words of the list under each chapter that has footnotes.
fn listed(rig: &Rig) -> Vec<Vec<String>> {
    let shell = rig.state.shell.borrow();
    let marks = shell.as_ref().expect("the shell").footnote_marks();
    let rows = marks.list().rows();
    let words = |row: &gtk::Button| {
        let line = row.child().expect("the line of a footnote");
        let words = line.last_child().and_downcast::<gtk::Label>();
        words.expect("its words").label().into()
    };
    rows.iter()
        .map(|rows| rows.iter().map(words).collect())
        .collect()
}

fn darlings(editor: &BookEditor) -> Vec<String> {
    let session = editor.session().borrow();
    let darlings = session.manuscript().items().darlings().iter();
    darlings.map(|darling| darling.reading_text()).collect()
}

/// A build without the module, or with it off, shows the footnotes, numbers them
/// through the book and loses no words when a mark is deleted.
fn shown_and_kept_without_the_module(app: &adw::Application) {
    let rig = Rig::new(app);
    let (editor, ids) = rig.open(&["uno due", "tre"]);
    let action = |name: &str| rig.window.lookup_action(name).is_some();
    assert!(!action("footnote") && !action("edit-footnote"));

    add(&editor, ids[1], 3, "la terza");
    add(&editor, ids[0], 3, "la prima");
    assert_eq!(buffer_text(&editor), format!("uno{MARK} due\ntre{MARK}"));
    assert_eq!(numerals(&editor), ["1", "2"], "a new one moves the numbers");
    assert_eq!(listed(&rig), [["la prima"], ["la terza"]]);
    assert_agree(&editor, "two footnotes");

    // The paper under the text has the room of the list, and the list is in it.
    let view = editor.view();
    wait_until("the room of the list", || {
        view.end_space_of(EndSpace::Footnotes, 0) > 0
    });
    let row = {
        let shell = rig.state.shell.borrow();
        shell
            .as_ref()
            .expect("the shell")
            .footnote_marks()
            .list()
            .rows()[0][0]
            .clone()
    };
    let under_the_text = || {
        let line = view.iter_location(&view.buffer().iter_at_offset(0));
        let (_, line_y) = view.buffer_to_window_coords(gtk::TextWindowType::Widget, 0, line.y());
        row.compute_bounds(view)
            .is_some_and(|row| row.y() > (line_y + line.height()) as f32)
    };
    wait_until("the list under the text", under_the_text);
    run_loop_for(std::time::Duration::from_millis(50));

    // Backspace after a mark keeps its words.
    place_caret(&editor, 4);
    backspace(&editor);
    assert_eq!(buffer_text(&editor), format!("uno due\ntre{MARK}"));
    assert_eq!(darlings(&editor), ["[la prima]"]);
    assert_eq!(numerals(&editor), ["1"]);
    assert_eq!(listed(&rig), [["la terza"]]);
    act(&rig.window, "undo");
    assert_eq!(footnotes(&editor).len(), 2);
    assert!(darlings(&editor).is_empty(), "one step brings both back");
    assert_agree(&editor, "a deleted footnote and Undo");

    // Letters typed over a selected mark take its place, and its words are kept.
    end_group(&editor);
    select(&editor, 3, 4);
    commit(&editor, "!");
    assert_eq!(buffer_text(&editor), format!("uno! due\ntre{MARK}"));
    assert_eq!(darlings(&editor), ["[la prima]"]);
    assert_agree(&editor, "a footnote written over");

    // A cut takes a footnote along: nothing goes to the Darlings.
    end_group(&editor);
    select(&editor, 12, 13);
    cut(&editor);
    assert_eq!(darlings(&editor).len(), 1);
    assert_eq!(buffer_text(&editor), "uno! due\ntre");
    end_group(&editor);
    place_caret(&editor, 0);
    view.emit_by_name::<()>("paste-clipboard", &[]);
    wait_until("the paste", || footnotes(&editor).len() == 1);
    settle();
    assert_eq!(footnotes(&editor), [(1, "la terza".to_owned())]);
    assert_eq!(numerals(&editor), ["1"]);
    assert_agree(&editor, "a moved footnote");

    let book = editor.id;
    drop(editor);
    reopened(&rig, book, |book| {
        let words: Vec<_> = book
            .footnotes()
            .iter()
            .map(|own| own.words.text())
            .collect();
        assert_eq!(words, ["la terza"]);
    });
    rig.finish();
}

/// The commands of the module.
#[cfg(feature = "footnotes")]
mod module {
    use super::*;
    use crate::ui::footnote_face::FootnoteEditor;
    use crate::ui::footnote_tools::FootnoteTools;
    use crate::ui::smoke::continuous_editor::switch_feature;
    use stesura_core::manuscript::Mark;

    pub(super) const FEATURE: &str = "footnotes";

    pub(super) fn run(app: &adw::Application) {
        written_from_the_keyboard(app);
        turned_off_with_a_book_open(app);
    }

    fn tools(rig: &Rig) -> Rc<FootnoteTools> {
        let shell = rig.state.shell.borrow();
        shell.as_ref().expect("the shell").footnotes().clone()
    }

    pub(super) fn face(rig: &Rig) -> Rc<dyn FootnoteEditor> {
        tools(rig).face().expect("the module offers its popover")
    }

    /// Closes the open popover as Esc does.
    fn leave(rig: &Rig) {
        let (popover, _, _) = face(rig).parts();
        popover.popdown();
        wait_until("the popover to close", || !popover.is_visible());
        settle();
    }

    pub(super) fn wait_open(rig: &Rig) -> gtk::TextView {
        let (popover, text, _) = face(rig).parts();
        wait_until("the popover", || popover.is_visible());
        text
    }

    /// The reference task BEN-06, the marks of the words, Undo inside the popover and
    /// the two ways out of the text.
    fn written_from_the_keyboard(app: &adw::Application) {
        let rig = Rig::new(app);
        switch_feature(&rig, None, FEATURE, true);
        let (editor, _) = rig.open(&["uno due", "tre"]);

        place_caret(&editor, 3);
        act(&rig.window, "footnote");
        let text = wait_open(&rig);
        text.buffer().insert_at_cursor("vedi la guida");
        let words = text.buffer();
        words.select_range(&words.iter_at_offset(8), &words.end_iter());
        act(&rig.window, "italic");
        leave(&rig);
        assert_eq!(footnotes(&editor), [(1, "vedi la guida".to_owned())]);
        let runs = {
            let session = editor.session().borrow();
            let words = session.manuscript().footnotes()[0].words.clone();
            words.0
        };
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[1].marks, [Mark::Emphasis]);
        assert_eq!(runs[1].text, "guida");
        // The sentence goes on after the number.
        assert_eq!(editor.view().buffer().cursor_position(), 4);
        assert!(editor.view().has_focus());
        assert_agree(&editor, "a written footnote");

        // The key opens the one beside the caret, with its marks; Undo is that of its
        // words while it is open.
        act(&rig.window, "footnote");
        let text = wait_open(&rig);
        let words = text.buffer();
        assert_eq!(footnotes(&editor).len(), 1);
        assert!(words
            .iter_at_offset(9)
            .has_tag(&words.tag_table().lookup("emphasis").expect("the tag")));
        words.insert_at_cursor("!");
        act(&rig.window, "undo");
        assert_eq!(
            words.text(&words.start_iter(), &words.end_iter(), true),
            "vedi la guida"
        );
        leave(&rig);
        assert_eq!(footnotes(&editor).len(), 1, "the book was not undone");

        // One left empty leaves nothing, and no step to undo.
        end_group(&editor);
        place_caret(&editor, 0);
        act(&rig.window, "footnote");
        wait_open(&rig);
        leave(&rig);
        assert_eq!(buffer_text(&editor), format!("uno{MARK} due\ntre"));
        assert!(darlings(&editor).is_empty());

        // Move to Darlings, and Undo with the words in place.
        let action = rig
            .window
            .lookup_action("edit-footnote")
            .expect("the action");
        action.activate(Some(&1u32.to_variant()));
        wait_open(&rig);
        face(&rig).parts().2.emit_clicked();
        wait_until("the footnote to go", || footnotes(&editor).is_empty());
        settle();
        assert_eq!(darlings(&editor), ["[vedi la guida]"]);
        act(&rig.window, "undo");
        assert_eq!(footnotes(&editor), [(1, "vedi la guida".to_owned())]);

        // Emptied, it goes the same way.
        action.activate(Some(&1u32.to_variant()));
        wait_open(&rig).buffer().set_text("");
        leave(&rig);
        assert_eq!(buffer_text(&editor), "uno due\ntre");
        assert_eq!(darlings(&editor), ["[vedi la guida]"]);
        assert_agree(&editor, "an emptied footnote");
        drop(editor);
        rig.finish();
    }

    /// Off, the commands go and the footnotes stay.
    fn turned_off_with_a_book_open(app: &adw::Application) {
        let rig = Rig::new(app);
        let (editor, ids) = rig.open(&["uno"]);
        add(&editor, ids[0], 3, "resta");
        let entries = || {
            let menu = editor.view().extra_menu().expect("the context menu");
            let last = menu.n_items() - 1;
            let entries = menu.item_link(last, "section").expect("a section");
            entries.n_items()
        };
        let without = entries();
        let offered = || rig.window.lookup_action("footnote").is_some();
        switch_feature(&rig, Some(&editor), FEATURE, true);
        assert!(offered());
        assert_eq!(entries(), without + 1);
        let accels = rig.state.app.accels_for_action("win.footnote");
        assert_eq!(accels.len(), 1);
        switch_feature(&rig, Some(&editor), FEATURE, false);
        assert!(!offered());
        assert_eq!(entries(), without);
        assert!(rig.state.app.accels_for_action("win.footnote").is_empty());
        assert_eq!(numerals(&editor), ["1"]);
        assert_eq!(listed(&rig), [["resta"]]);
        assert_eq!(footnotes(&editor).len(), 1);
        drop(editor);
        rig.finish();
    }
}

/// The footnotes on pages.
#[cfg(all(feature = "footnotes", feature = "page-views"))]
mod pages {
    use super::*;
    use crate::ui::paged::{PagedView, SINGLE};
    use crate::ui::smoke::continuous_editor::switch_feature;
    use crate::ui::smoke::page_views::{choose, press};

    /// The list is under the text or on pages of its own; a click opens a footnote
    /// from its number and from the list; the caret passes the pages of the list.
    pub(super) fn run(app: &adw::Application) {
        let rig = Rig::new(app);
        switch_feature(&rig, None, "page-views", true);
        switch_feature(&rig, None, module::FEATURE, true);
        let (editor, ids) = rig.open(&["uno due", "tre"]);
        add(&editor, ids[0], 3, "la prima");
        choose(&rig, SINGLE);
        let view = editor.page().area.surface().text();
        let view = view.downcast::<PagedView>().expect("the pages");
        let page_count = || view.footnotes_shown().len();
        assert_eq!(view.footnotes_shown(), [vec![1], vec![]]);

        // On the number in the text, then on the words of the list.
        for in_list in [false, true] {
            let (x, y) = view
                .footnote_point(1, in_list)
                .expect("a place on the page");
            assert!(view.open_mark_at(x, y), "in the list: {in_list}");
            let text = module::wait_open(&rig);
            let words = text.buffer();
            assert_eq!(
                words.text(&words.start_iter(), &words.end_iter(), true),
                "la prima"
            );
            module::face(&rig).parts().0.popdown();
            settle();
        }

        // So long a footnote takes pages after that of the text.
        let long = "parola ".repeat(2500);
        add(&editor, ids[0], 0, long.trim_end());
        wait_until("the pages of the footnotes", || page_count() > 3);
        let shown = view.footnotes_shown();
        assert_eq!(shown[0][0], 1, "it starts under the text");
        assert_eq!(shown[1], [1]);
        assert_eq!(shown.last().expect("a page"), &Vec::<usize>::new());
        place_caret(&editor, 2);
        press(
            &editor,
            gtk::gdk::Key::Page_Down,
            gtk::gdk::ModifierType::empty(),
        );
        assert!(
            editor.view().buffer().cursor_position() >= 10,
            "Page Down goes on to the next chapter"
        );
        drop(view);
        drop(editor);
        rig.finish();
    }
}
