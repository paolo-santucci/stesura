//! Check `ime-dead-key` (criterion A-IME-AUTO, FR-09, EC-08).
//!
//! Runs with `GTK_IM_MODULE=gtk-im-context-simple`: `xdotool` presses the
//! dead grave key and then `e` in the sheet view, once inside a chapter and
//! once at the last position of a chapter. The view's `preedit-changed` signal
//! and the buffer's `insert-text` signal are observed; the text must contain
//! "è" once and the chapter separator must survive. The result is labelled
//! automated, Xvfb, simple input method. It is never IBus evidence (NFR-05):
//! IBus stays manual. Exit codes: 0 pass, 1 fail.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::glib::translate::IntoGlib;
use gtk::prelude::*;
use stesura_chapter_sheets_spike::fixture::ChapterText;
use uuid::Uuid;

use super::latency::{
    evidence_line, focus_window, json_string, print_evidence, spawn_xdotool, wait_pumping,
};
use super::{open, pump};

const IM_MODULE: &str = "gtk-im-context-simple";
const KEY_TIMEOUT: Duration = Duration::from_secs(10);
const COMPOSED: &str = "è";
/// Times the dead key is sent when GDK translated it to keyval 0 (see `press_dead_grave_e`).
const DEAD_KEY_ATTEMPTS: u32 = 3;

/// What one dead-key sequence did to the view.
struct DeadKeyObservation {
    /// A non-empty preedit string was reported while composing.
    preedit_seen: bool,
    /// Every text the buffer received through `insert-text`.
    commits: Vec<String>,
    text_before: String,
    text_after: String,
    /// Scalar offset of the insertion point before the keys.
    caret: usize,
}

/// The three booleans of the record, for one sequence.
#[derive(Debug, PartialEq, Eq)]
struct Judgement {
    preedit_seen: bool,
    committed_once: bool,
    separator_kept: bool,
}

fn count_of(text: &str, needle: &str) -> usize {
    text.matches(needle).count()
}

/// Judges one sequence: a preedit was shown, exactly "è" was inserted once
/// (and is in the text once more than before), and no chapter separator moved
/// or disappeared.
fn judge(seen: &DeadKeyObservation) -> Judgement {
    let committed_once = seen.commits == [COMPOSED]
        && count_of(&seen.text_after, COMPOSED) == count_of(&seen.text_before, COMPOSED) + 1;
    let same_separators = count_of(&seen.text_after, "\n") == count_of(&seen.text_before, "\n");
    // The character that followed the caret must now follow the new letter.
    let follower_kept =
        seen.text_after.chars().nth(seen.caret + 1) == seen.text_before.chars().nth(seen.caret);
    Judgement {
        preedit_seen: seen.preedit_seen,
        committed_once,
        separator_kept: same_separators && follower_kept,
    }
}

fn three_chapters() -> (Vec<ChapterText>, Vec<String>) {
    let chapter = |n: u128, prose: &str| ChapterText {
        id: Uuid::from_u128(n),
        prose: prose.to_owned(),
    };
    (
        vec![
            chapter(1, "la città dorme sotto la luna"),
            chapter(2, "il silenzio dell’alba"),
            chapter(3, "è tardi"),
        ],
        vec!["Uno".to_owned(), "Due".to_owned(), "Tre".to_owned()],
    )
}

/// Presses `key` with xdotool and lets GTK handle it; false when xdotool failed.
fn send_key(key: &str) -> bool {
    let Ok(mut child) = spawn_xdotool(&["key", "--clearmodifiers", key]) else {
        return false;
    };
    let sent = wait_pumping(&mut child, KEY_TIMEOUT);
    pump(150);
    sent
}

/// Sends dead grave then `e` at scalar offset `caret` and observes the view.
fn press_dead_grave_e(harness: &super::Harness, caret: usize) -> Option<DeadKeyObservation> {
    let view = &harness.view;
    let buffer = view.buffer();
    let preedit_seen = Rc::new(RefCell::new(false));
    let commits = Rc::new(RefCell::new(Vec::<String>::new()));
    let seen = Rc::clone(&preedit_seen);
    let preedit_id = view.connect_local("preedit-changed", false, move |values| {
        let preedit = values.get(1).and_then(|v| v.get::<String>().ok());
        if preedit.is_some_and(|text| !text.is_empty()) {
            *seen.borrow_mut() = true;
        }
        None
    });
    let inserted = Rc::clone(&commits);
    let insert_id = buffer.connect_insert_text(move |_, _, text| {
        inserted.borrow_mut().push(text.to_owned());
    });
    buffer.place_cursor(&buffer.iter_at_offset(caret as i32));
    // The keyval GDK translated for the last key press, 0 when the translation
    // failed. xdotool maps a keysym that is not on the keyboard to a spare
    // keycode and restores it at once; when GDK reads its keymap after the
    // restore, the press arrives as keyval 0. That is the transport failing,
    // not the input method, so the dead key is sent again, at most
    // `DEAD_KEY_ATTEMPTS` times. Any other keyval is judged as it comes.
    let last_keyval = Rc::new(Cell::new(0u32));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let recorded = Rc::clone(&last_keyval);
    keys.connect_key_pressed(move |_, keyval, _, _| {
        recorded.set(keyval.into_glib());
        gtk::glib::Propagation::Proceed
    });
    harness.window.add_controller(keys.clone());
    view.grab_focus();
    pump(200);
    let text_before = view.text();
    let mut typed = false;
    for _attempt in 0..DEAD_KEY_ATTEMPTS {
        last_keyval.set(0);
        typed = send_key("dead_grave");
        if !typed || last_keyval.get() != 0 {
            break;
        }
    }
    typed = typed && send_key("e");
    harness.window.remove_controller(&keys);
    view.disconnect(preedit_id);
    buffer.disconnect(insert_id);
    typed.then(|| DeadKeyObservation {
        preedit_seen: *preedit_seen.borrow(),
        commits: commits.borrow().clone(),
        text_before,
        text_after: view.text(),
        caret,
    })
}

/// Runs the check; see the module documentation.
pub fn run() -> i32 {
    // GTK picks the input method when the first text view is built.
    std::env::set_var("GTK_IM_MODULE", IM_MODULE);
    let (chapters, titles) = three_chapters();
    let first_len = chapters[0].prose.chars().count();
    let harness = match open(chapters, &titles, 900, 600) {
        Ok(harness) => harness,
        Err(error) => {
            eprintln!("ime-dead-key: manuscript rejected: {error}");
            return 1;
        }
    };
    pump(1500);
    if let Err(message) = focus_window(&harness.window) {
        eprintln!("ime-dead-key: {message}");
        return 1;
    }
    let chapter_count = harness.view.chapter_count();
    // Inside chapter 1, then at the last position of chapter 1, whose next
    // character is the virtual separator.
    let inside = press_dead_grave_e(&harness, 5);
    let at_end = press_dead_grave_e(&harness, first_len + 1);
    let (Some(inside), Some(at_end)) = (inside, at_end) else {
        eprintln!("ime-dead-key: xdotool could not send the keys");
        return 1;
    };
    let (inside, at_end) = (judge(&inside), judge(&at_end));
    let chapters_unchanged = harness.view.chapter_count() == chapter_count;
    let passed = inside.preedit_seen
        && inside.committed_once
        && inside.separator_kept
        && at_end.preedit_seen
        && at_end.committed_once
        && at_end.separator_kept
        && chapters_unchanged;
    let metrics = [
        (
            "preedit_seen",
            (inside.preedit_seen && at_end.preedit_seen).to_string(),
        ),
        (
            "committed_once",
            (inside.committed_once && at_end.committed_once).to_string(),
        ),
        ("separator_kept", at_end.separator_kept.to_string()),
        ("chapters_unchanged", chapters_unchanged.to_string()),
        ("im_module", json_string(IM_MODULE)),
        (
            "label",
            json_string("automated, Xvfb, gtk-im-context-simple, not IBus"),
        ),
    ];
    let detail = "dead_grave then e; automated, Xvfb, simple context, not IBus evidence";
    print_evidence(&evidence_line("A-IME-AUTO", passed, &metrics, detail));
    i32::from(!passed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed(preedit: bool, commits: &[&str], before: &str, after: &str) -> DeadKeyObservation {
        DeadKeyObservation {
            preedit_seen: preedit,
            commits: commits.iter().map(|s| (*s).to_owned()).collect(),
            text_before: before.to_owned(),
            text_after: after.to_owned(),
            caret: 4,
        }
    }

    #[test]
    fn one_commit_of_e_grave_with_a_preedit_is_a_pass() {
        let outcome = judge(&observed(true, &["è"], "casa\nfine", "casaè\nfine"));
        assert!(outcome.preedit_seen && outcome.committed_once && outcome.separator_kept);
    }

    #[test]
    fn two_commits_or_no_preedit_are_not_a_pass() {
        let two = judge(&observed(true, &["è", "è"], "casa\nfine", "casaèè\nfine"));
        assert!(!two.committed_once);
        let none = judge(&observed(false, &["è"], "casa\nfine", "casaè\nfine"));
        assert!(!none.preedit_seen);
    }

    #[test]
    fn a_removed_separator_is_detected() {
        let outcome = judge(&observed(true, &["è"], "casa\nfine", "casaèfine"));
        assert!(!outcome.separator_kept);
    }

    #[test]
    fn a_composed_text_that_is_not_in_the_buffer_is_not_committed_once() {
        let outcome = judge(&observed(true, &["è"], "casa\nfine", "casa\nfine"));
        assert!(!outcome.committed_once);
    }
}
