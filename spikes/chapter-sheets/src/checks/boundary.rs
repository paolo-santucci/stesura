//! Check `boundary-edits` (criterion A-BOUNDARY, FR-05 and FR-06).
//!
//! Every scenario edits the 100-chapter fixture through the real GTK entry
//! points (interactive insert/delete, the `backspace`, `delete-from-cursor`
//! and `paste-clipboard` action signals) and then compares the buffer with the
//! projection of the mirrored `Manuscript`. Progress goes to stderr: stdout
//! carries only the EvidenceRecord line.
//!
//! The IME scenario is a synthetic commit: it performs what GTK's commit
//! handler performs (delete the selection, insert the committed text) in one
//! user action. It is not evidence about any input method (NFR-05).

#[path = "../boundary_guard.rs"]
mod boundary_guard;

use std::cell::RefCell;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use stesura_chapter_sheets_spike::fixture;
use stesura_core::manuscript::Manuscript;

use super::{open, pump, Harness};
use boundary_guard::BoundaryGuard;

const WINDOW: (i32, i32) = (900, 1200);
const SETTLE_MS: u64 = 120;
const GEOMETRY_TOLERANCE_PX: f64 = 0.01;

/// Everything a scenario needs: the view, the guarded mirror and the marks.
struct Rig {
    harness: Harness,
    mirror: Rc<RefCell<Manuscript>>,
    guard: BoundaryGuard,
    starts: Vec<gtk::TextMark>,
}

impl Rig {
    fn buffer(&self) -> gtk::TextBuffer {
        self.harness.view.buffer()
    }

    fn start_offset(&self, chapter: usize) -> i32 {
        self.buffer().iter_at_mark(&self.starts[chapter]).offset()
    }

    /// Offset of the last character of `chapter`, before the virtual newline.
    fn end_offset(&self, chapter: usize) -> i32 {
        match self.starts.get(chapter + 1) {
            Some(next) => self.buffer().iter_at_mark(next).offset() - 1,
            None => self.buffer().end_iter().offset(),
        }
    }

    fn place_cursor_at(&self, offset: i32) {
        let buffer = self.buffer();
        buffer.place_cursor(&buffer.iter_at_offset(offset));
    }

    fn select(&self, from: i32, to: i32) {
        let buffer = self.buffer();
        buffer.select_range(&buffer.iter_at_offset(from), &buffer.iter_at_offset(to));
    }

    fn show_chapter(&self, chapter: usize) {
        let buffer = self.buffer();
        let at = buffer.iter_at_mark(&self.starts[chapter]);
        // Measuring the line validates the layout up to it, so the scroll
        // target is exact instead of an estimate.
        let target = f64::from(self.harness.view.iter_location(&at).y());
        self.harness.scroller.vadjustment().set_value(target);
        pump(SETTLE_MS * 2);
    }
}

fn build_rig() -> Result<Rig, String> {
    let book = fixture::book(1);
    let manuscript = stesura_chapter_sheets_spike::fixture::manuscript(&book.chapters)
        .map_err(|e| e.to_string())?;
    let projection = manuscript.project();
    let harness =
        open(book.chapters, &book.titles, WINDOW.0, WINDOW.1).map_err(|e| e.to_string())?;
    let buffer = harness.view.buffer();
    let starts: Vec<gtk::TextMark> = projection
        .spans
        .iter()
        .map(|span| {
            let at = buffer.iter_at_offset(span.characters.start as i32);
            buffer.create_mark(None, &at, true)
        })
        .collect();
    let mirror = Rc::new(RefCell::new(manuscript));
    let guard = BoundaryGuard::attach(&buffer, Rc::clone(&mirror), starts.clone());
    pump(SETTLE_MS);
    Ok(Rig {
        harness,
        mirror,
        guard,
        starts,
    })
}

/// Why a scenario ended in failure; empty when it held.
type Problems = Vec<String>;

/// The end-of-scenario checks, run in every case (EC-07).
fn verify_end_state(rig: &Rig, problems: &mut Problems) {
    pump(SETTLE_MS);
    let projection = rig.mirror.borrow().project();
    if rig.harness.view.text() != projection.text {
        problems.push("buffer text differs from Manuscript::project().text".into());
    }
    let chapters = rig.mirror.borrow().chapters().len();
    if chapters != fixture::CHAPTER_COUNT {
        problems.push(format!("chapter count {chapters}"));
    }
    let buffer = rig.buffer();
    for (index, span) in projection.spans.iter().enumerate() {
        let mark_at = buffer.iter_at_mark(&rig.starts[index]).offset() as usize;
        if mark_at != span.characters.start {
            problems.push(format!(
                "chapter {index} starts at {mark_at}, projection says {}",
                span.characters.start
            ));
            break;
        }
    }
    let drawn = rig.harness.view.drawn_rects();
    if drawn.is_empty() {
        problems.push("no sheet drawn".into());
    }
    for (index, rect) in &drawn {
        let Some(now) = rig.harness.view.sheet_rect_of(*index) else {
            problems.push(format!("chapter {index} has no sheet rectangle"));
            continue;
        };
        let aligned = (rect.top - now.top).abs() < GEOMETRY_TOLERANCE_PX
            && (rect.bottom - now.bottom).abs() < GEOMETRY_TOLERANCE_PX;
        if !aligned {
            problems.push(format!("chapter {index} sheet is stale or misaligned"));
        }
    }
}

/// A scenario: edits through GTK, returns how many edits it expects rejected.
struct Scenario {
    name: &'static str,
    /// Chapter scrolled into view before the edit.
    chapter: usize,
    expected_rejections: u32,
    /// The buffer must differ from its start text afterwards: guards against
    /// a scenario that silently does nothing.
    changes_text: bool,
    edit: fn(&Rig),
}

fn typing_at_last_character(rig: &Rig) {
    let buffer = rig.buffer();
    rig.place_cursor_at(rig.end_offset(10));
    buffer.insert_interactive_at_cursor("x", true);
    pump(SETTLE_MS);
    buffer.backspace(&mut buffer.iter_at_mark(&buffer.get_insert()), true, true);
}

fn enter_at_chapter_end(rig: &Rig) {
    rig.place_cursor_at(rig.end_offset(20));
    rig.buffer().insert_interactive_at_cursor("\n", true);
}

fn backspace_at_first_character(rig: &Rig) {
    rig.place_cursor_at(rig.start_offset(30));
    rig.harness.view.emit_by_name::<()>("backspace", &[]);
}

fn delete_at_last_character(rig: &Rig) {
    rig.place_cursor_at(rig.end_offset(31));
    rig.harness
        .view
        .emit_by_name::<()>("delete-from-cursor", &[&gtk::DeleteType::Chars, &1i32]);
}

fn delete_selection_across_two_chapters(rig: &Rig) {
    rig.select(rig.start_offset(50) + 40, rig.start_offset(51) + 25);
    rig.harness
        .view
        .emit_by_name::<()>("delete-from-cursor", &[&gtk::DeleteType::Chars, &1i32]);
}

fn delete_selection_across_the_empty_chapter(rig: &Rig) {
    rig.select(rig.start_offset(35) + 10, rig.start_offset(38) + 10);
    rig.buffer().delete_selection(true, true);
}

fn delete_selection_into_the_trailing_chapter(rig: &Rig) {
    rig.select(rig.start_offset(98) + 30, rig.buffer().end_iter().offset());
    rig.buffer().delete_selection(true, true);
}

fn paste_with_newline_across_a_boundary(rig: &Rig) {
    let display = gtk::prelude::WidgetExt::display(&rig.harness.window);
    display.clipboard().set_text("first\nsecond");
    rig.select(rig.start_offset(60) + 15, rig.start_offset(61) + 15);
    rig.harness.view.emit_by_name::<()>("paste-clipboard", &[]);
    pump(SETTLE_MS * 2);
}

fn synthetic_commit_over_a_boundary_selection(rig: &Rig) {
    let buffer = rig.buffer();
    rig.select(rig.start_offset(70) + 5, rig.start_offset(71) + 5);
    buffer.begin_user_action();
    buffer.delete_selection(true, true);
    buffer.insert_interactive_at_cursor("è", true);
    buffer.end_user_action();
}

fn commit_at_a_boundary(rig: &Rig) {
    rig.place_cursor_at(rig.start_offset(80));
    rig.buffer().insert_interactive_at_cursor("è", true);
}

fn typing_in_the_empty_chapter_and_the_trailing_chapter(rig: &Rig) {
    let buffer = rig.buffer();
    rig.place_cursor_at(rig.start_offset(36));
    buffer.insert_interactive_at_cursor("a", true);
    rig.place_cursor_at(buffer.end_iter().offset());
    buffer.insert_interactive_at_cursor("z", true);
}

fn unsupported_character_is_rejected(rig: &Rig) {
    rig.place_cursor_at(rig.start_offset(90) + 3);
    rig.buffer().insert_interactive_at_cursor("a\rb", true);
}

fn paste_with_unsupported_character_keeps_the_deletion_only(rig: &Rig) {
    rig.select(rig.start_offset(92) + 4, rig.start_offset(93) + 4);
    let buffer = rig.buffer();
    buffer.begin_user_action();
    buffer.delete_selection(true, true);
    buffer.insert_interactive_at_cursor("a\rb", true);
    buffer.end_user_action();
}

const SCENARIOS: [Scenario; 13] = [
    Scenario {
        name: "typing at the last character",
        changes_text: false,
        chapter: 10,
        expected_rejections: 0,
        edit: typing_at_last_character,
    },
    Scenario {
        name: "Enter at the end of a chapter",
        changes_text: true,
        chapter: 20,
        expected_rejections: 0,
        edit: enter_at_chapter_end,
    },
    Scenario {
        name: "Backspace at the first character",
        changes_text: false,
        chapter: 30,
        expected_rejections: 0,
        edit: backspace_at_first_character,
    },
    Scenario {
        name: "Delete at the last character",
        changes_text: false,
        chapter: 31,
        expected_rejections: 0,
        edit: delete_at_last_character,
    },
    Scenario {
        name: "selection across two chapters, Delete",
        changes_text: true,
        chapter: 50,
        expected_rejections: 0,
        edit: delete_selection_across_two_chapters,
    },
    Scenario {
        name: "selection across the empty chapter",
        changes_text: true,
        chapter: 35,
        expected_rejections: 0,
        edit: delete_selection_across_the_empty_chapter,
    },
    Scenario {
        name: "selection into the trailing chapter",
        changes_text: true,
        chapter: 98,
        expected_rejections: 0,
        edit: delete_selection_into_the_trailing_chapter,
    },
    Scenario {
        name: "paste with newline across a boundary",
        changes_text: true,
        chapter: 60,
        expected_rejections: 0,
        edit: paste_with_newline_across_a_boundary,
    },
    Scenario {
        name: "synthetic commit over a boundary selection",
        changes_text: true,
        chapter: 70,
        expected_rejections: 0,
        edit: synthetic_commit_over_a_boundary_selection,
    },
    Scenario {
        name: "commit at a chapter start",
        changes_text: true,
        chapter: 80,
        expected_rejections: 0,
        edit: commit_at_a_boundary,
    },
    Scenario {
        name: "typing in the empty and trailing chapter",
        changes_text: true,
        chapter: 36,
        expected_rejections: 0,
        edit: typing_in_the_empty_chapter_and_the_trailing_chapter,
    },
    Scenario {
        name: "unsupported character is rejected",
        changes_text: false,
        chapter: 90,
        expected_rejections: 1,
        edit: unsupported_character_is_rejected,
    },
    Scenario {
        name: "unsupported paste keeps the deletion only",
        changes_text: true,
        chapter: 92,
        expected_rejections: 1,
        edit: paste_with_unsupported_character_keeps_the_deletion_only,
    },
];

/// An edit the guard cannot express: a start mark that was deleted.
fn inexpressible_edit_is_rejected(problems: &mut Problems) -> u32 {
    let buffer = gtk::TextBuffer::new(None);
    let book = fixture::book(1);
    let chapters = book.chapters[..3].to_vec();
    let manuscript = stesura_chapter_sheets_spike::fixture::manuscript(&chapters)
        .expect("fixture chapters are valid");
    let projection = manuscript.project();
    buffer.set_text(&projection.text);
    let starts: Vec<gtk::TextMark> = projection
        .spans
        .iter()
        .map(|span| {
            buffer.create_mark(
                None,
                &buffer.iter_at_offset(span.characters.start as i32),
                true,
            )
        })
        .collect();
    let mirror = Rc::new(RefCell::new(manuscript));
    let guard = BoundaryGuard::attach(&buffer, Rc::clone(&mirror), starts.clone());
    buffer.delete_mark(&starts[1]);
    let from = projection.spans[0].characters.end as i32 - 2;
    let to = projection.spans[1].characters.start as i32 + 2;
    buffer.delete(
        &mut buffer.iter_at_offset(from),
        &mut buffer.iter_at_offset(to),
    );
    let unchanged = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true) == projection.text;
    if !unchanged || mirror.borrow().project().text != projection.text {
        problems.push("inexpressible edit changed the buffer or the mirror".into());
    }
    guard.rejections()
}

fn run_scenario(rig: &Rig, scenario: &Scenario) -> Problems {
    let mut problems = Problems::new();
    rig.show_chapter(scenario.chapter);
    let before = rig.guard.rejections();
    let text_before = rig.harness.view.text();
    (scenario.edit)(rig);
    if (rig.harness.view.text() != text_before) != scenario.changes_text {
        problems.push(format!("changes_text expected {}", scenario.changes_text));
    }
    let rejected = rig.guard.rejections() - before;
    if rejected != scenario.expected_rejections {
        problems.push(format!(
            "{rejected} rejection(s), expected {}",
            scenario.expected_rejections
        ));
    }
    verify_end_state(rig, &mut problems);
    problems
}

/// One JSON line, schema stesura.m3.evidence/1. Field values contain no
/// characters that need escaping.
fn evidence_line(
    pass: bool,
    chapters_checked: usize,
    equals_projection: bool,
    detail: &str,
) -> String {
    let rustc = option_env!("RUSTC_VERSION").unwrap_or("rustc-unrecorded");
    let commit = std::env::var("GITHUB_SHA").unwrap_or_else(|_| "local".into());
    let runner = std::env::var("RUNNER_NAME").unwrap_or_else(|_| "local".into());
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    format!(
        "{{\"schema\":\"stesura.m3.evidence/1\",\"experiment\":\"a\",\"criterion\":\"A-BOUNDARY\",\
         \"result\":\"{}\",\"kind\":\"automated\",\"environment\":{{\"gtk\":\"{}.{}.{}\",\"adw\":\"{}.{}.{}\",\
         \"rustc\":\"{rustc}\",\"backend\":\"x11-xvfb\",\"profile\":\"{profile}\",\"commit\":\"{commit}\",\
         \"runner\":\"{runner}\"}},\"metrics\":{{\"chapters_checked\":{chapters_checked},\
         \"buffer_equals_projection\":{equals_projection}}},\"detail\":\"{detail}\"}}",
        if pass { "pass" } else { "fail" },
        gtk::major_version(), gtk::minor_version(), gtk::micro_version(),
        adw::major_version(), adw::minor_version(), adw::micro_version(),
    )
}

/// Runs the scenarios; exit 0 only after printing a passing record.
pub fn run() -> i32 {
    // Fatal criticals turn an invalidated-iterator warning into a failure (EC-22).
    glib::log_set_always_fatal(glib::LogLevels::LEVEL_ERROR | glib::LogLevels::LEVEL_CRITICAL);
    let rig = match build_rig() {
        Ok(rig) => rig,
        Err(error) => {
            eprintln!("cannot build the fixture: {error}");
            return 1;
        }
    };
    let mut failed = 0usize;
    for scenario in &SCENARIOS {
        let problems = run_scenario(&rig, scenario);
        if problems.is_empty() {
            eprintln!("ok   {}", scenario.name);
        } else {
            failed += 1;
            eprintln!("FAIL {}: {}", scenario.name, problems.join("; "));
        }
    }
    let mut problems = Problems::new();
    let rejections = inexpressible_edit_is_rejected(&mut problems);
    if rejections != 1 {
        problems.push(format!(
            "{rejections} rejection(s) for the inexpressible edit, expected 1"
        ));
    }
    if problems.is_empty() {
        eprintln!("ok   inexpressible edit is rejected");
    } else {
        failed += 1;
        eprintln!("FAIL inexpressible edit: {}", problems.join("; "));
    }
    let equal = rig.harness.view.text() == rig.mirror.borrow().project().text;
    let pass = failed == 0 && equal;
    let detail = format!("{} scenarios, {failed} failed", SCENARIOS.len() + 1);
    println!(
        "{}",
        evidence_line(pass, rig.mirror.borrow().chapters().len(), equal, &detail)
    );
    if pass {
        0
    } else {
        1
    }
}
