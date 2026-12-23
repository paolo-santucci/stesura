//! Pure decision of how a buffer edit is routed.
//!
//! The edit bridge (M6D-05, M6D-07) classifies every GTK buffer signal into a
//! [`SignalShape`], asks the session, and maps the answer to a [`BridgeAction`]
//! with [`decide`]. Nothing here touches GTK or the session: plain values in,
//! plain values out, so the table of spec 5.1.8 is testable without a display.
//! Offsets are Unicode scalar values, as in the manuscript projection.

// The bridge that calls this module arrives in a later task.
#![cfg_attr(not(test), allow(dead_code))]

use std::borrow::Cow;

/// What an edit signal looks like once offsets are mapped to chapters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SignalShape {
    /// `insert-text` inside one chapter with text that needs no sanitising.
    InsertInChapter,
    /// `insert-text` whose text [`needs_sanitising`] (primary selection, drop).
    InsertNeedingSanitising,
    /// `delete-range` inside one chapter.
    DeleteInChapter,
    /// `delete-range` that is exactly one virtual separator.
    DeleteExactSeparator,
    /// `delete-range` that covers a separator and more.
    DeleteAcrossChapters,
}

/// The session's answer to the `replace` call made for a signal.
///
/// `K` is the boundary key and `E` the error; the bridge instantiates them
/// with the session's types, which keeps this module free of the core crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Outcome<K, E> {
    /// The edit was applied.
    Applied,
    /// The edit changed nothing.
    Unchanged,
    /// The range is exactly a separator reached by a key.
    BoundaryKey(K),
    /// The session refused or failed the edit.
    Failed(E),
}

/// What the bridge's before-handler does with a signal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BridgeAction<K, E> {
    /// Return at once: the bridge itself is applying a change.
    Return,
    /// Let GTK apply the edit unchanged.
    Pass,
    /// Stop the emission and do nothing else.
    Stop,
    /// Stop the emission and show the error as a toast.
    StopWithToast(E),
    /// Stop the emission and replay the text session-first as a paste.
    StopReplayAsPaste,
    /// Stop the emission and run `join_at_boundary` from an idle callback.
    StopQueueJoin(K),
    /// Stop the emission and replay one deletion per chapter under the guard.
    StopReplayPerChapter,
}

/// Which key reached a separator, by the side of the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BoundarySide {
    /// The caret is after the separator.
    Backspace,
    /// The caret is before the separator.
    Delete,
}

/// The bridge flags that gate every signal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct BridgeState {
    /// The bridge is applying a change to the buffer itself.
    pub(super) applying: bool,
    /// A signal of the current user action was refused.
    pub(super) refused: bool,
}

impl BridgeState {
    /// Record a refusal; later signals of the same user action are stopped.
    pub(super) fn refuse(&mut self) {
        self.refused = true;
    }

    /// Clear the refusal at `end-user-action`.
    pub(super) fn end_user_action(&mut self) {
        self.refused = false;
    }
}

/// Whether pasted or dropped text must be rewritten by [`sanitize_paste`].
pub(super) fn needs_sanitising(text: &str) -> bool {
    text.contains(['\r', '\0', '\u{FFFC}'])
}

/// Rewrite CRLF and lone CR to LF and drop NUL and U+FFFC (M6D-07).
///
/// Clean text is returned borrowed. The scan and the rewrite are single
/// passes, so the cost is linear in the size of the text.
pub(super) fn sanitize_paste(text: &str) -> Cow<'_, str> {
    if !needs_sanitising(text) {
        return Cow::Borrowed(text);
    }
    let mut clean = String::with_capacity(text.len());
    // Walk the scalars once; a CR is written as LF and a LF that follows a CR
    // is skipped so that CRLF becomes a single LF.
    let mut after_cr = false;
    for scalar in text.chars() {
        match scalar {
            '\0' | '\u{FFFC}' => {}
            '\r' => {
                clean.push('\n');
                after_cr = true;
                continue;
            }
            '\n' if after_cr => {}
            other => clean.push(other),
        }
        after_cr = false;
    }
    Cow::Owned(clean)
}

/// Classify a deletion of `start..end` (scalar offsets) against the sorted
/// offsets of the virtual separators.
pub(super) fn classify_deletion(start: usize, end: usize, separators: &[usize]) -> SignalShape {
    // A separator at offset s is the scalar s..s + 1; the list is sorted, so
    // the ones inside the range are a contiguous run found by binary search.
    let first = separators.partition_point(|&s| s < start);
    let last = separators.partition_point(|&s| s < end);
    match last - first {
        0 => SignalShape::DeleteInChapter,
        1 if end - start == 1 => SignalShape::DeleteExactSeparator,
        _ => SignalShape::DeleteAcrossChapters,
    }
}

/// The key that produced a deletion of the single separator `start..end`,
/// from the caret; `None` when the caret is on neither side.
pub(super) fn boundary_key_side(start: usize, end: usize, caret: usize) -> Option<BoundarySide> {
    if caret == end {
        Some(BoundarySide::Backspace)
    } else if caret == start {
        Some(BoundarySide::Delete)
    } else {
        None
    }
}

/// Map a signal and the session's answer to the bridge action (table 5.1.8).
///
/// `outcome` is read only for the rows that call the session; for the first
/// rows (`applying`, refused action, text needing sanitising) the bridge has
/// no answer and passes any value.
pub(super) fn decide<K, E>(
    state: BridgeState,
    shape: SignalShape,
    outcome: Outcome<K, E>,
) -> BridgeAction<K, E> {
    if state.applying {
        return BridgeAction::Return;
    }
    if state.refused {
        return BridgeAction::Stop;
    }
    if shape == SignalShape::InsertNeedingSanitising {
        return BridgeAction::StopReplayAsPaste;
    }
    match (outcome, shape) {
        (Outcome::Failed(error), _) => BridgeAction::StopWithToast(error),
        (Outcome::Unchanged, _) => BridgeAction::Pass,
        (Outcome::BoundaryKey(key), SignalShape::DeleteExactSeparator) => {
            BridgeAction::StopQueueJoin(key)
        }
        // A key for any other shape breaks the session contract (EC-26);
        // the safe answer is to leave the buffer untouched.
        (Outcome::BoundaryKey(_), _) => BridgeAction::Stop,
        (Outcome::Applied, SignalShape::DeleteAcrossChapters) => BridgeAction::StopReplayPerChapter,
        // A bare separator is always answered with a key; "applied" is stopped
        // so GTK never deletes a separator.
        (Outcome::Applied, SignalShape::DeleteExactSeparator) => BridgeAction::Stop,
        (Outcome::Applied, _) => BridgeAction::Pass,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Action = BridgeAction<&'static str, &'static str>;
    type Result = Outcome<&'static str, &'static str>;

    fn live() -> BridgeState {
        BridgeState {
            applying: false,
            refused: false,
        }
    }

    fn run(shape: SignalShape, outcome: Result) -> Action {
        decide(live(), shape, outcome)
    }

    #[test]
    fn sanitize_converts_line_endings() {
        assert_eq!(sanitize_paste("a\r\nb\rc"), "a\nb\nc");
        assert_eq!(sanitize_paste("a\r\n\r\nb"), "a\n\nb");
    }

    #[test]
    fn sanitize_removes_nul_and_object_replacement() {
        assert_eq!(sanitize_paste("x\0y\u{FFFC}z"), "xyz");
        assert_eq!(sanitize_paste("\0\u{FFFC}\0"), "");
    }

    #[test]
    fn sanitize_borrows_clean_text_and_keeps_unicode() {
        assert!(matches!(sanitize_paste("plain\ntext"), Cow::Borrowed(_)));
        let text = "È🌱漢é";
        assert!(matches!(sanitize_paste(text), Cow::Borrowed(t) if t == text));
        assert!(needs_sanitising("a\rb"));
        assert!(!needs_sanitising(text));
    }

    #[test]
    fn sanitize_is_linear_in_the_input_size() {
        let unit = "ab\r\ncd\0\u{FFFC}";
        let time = |copies: usize| {
            let text = unit.repeat(copies);
            let start = std::time::Instant::now();
            let out = sanitize_paste(&text);
            assert!(!out.contains('\r') && !out.contains('\0'));
            start.elapsed()
        };
        let small = (0..9).map(|_| time(100_000)).min().unwrap();
        let large = (0..9).map(|_| time(200_000)).min().unwrap();
        assert!(large.as_secs_f64() < small.as_secs_f64().max(1e-4) * 3.0);
    }

    #[test]
    fn edit_inside_a_chapter_follows_the_session() {
        assert_eq!(
            run(SignalShape::InsertInChapter, Outcome::Applied),
            Action::Pass
        );
        assert_eq!(
            run(SignalShape::DeleteInChapter, Outcome::Applied),
            Action::Pass
        );
        assert_eq!(
            run(SignalShape::InsertInChapter, Outcome::Unchanged),
            Action::Pass
        );
        assert_eq!(
            run(SignalShape::InsertInChapter, Outcome::Failed("e")),
            Action::StopWithToast("e")
        );
        assert_eq!(
            run(SignalShape::DeleteInChapter, Outcome::Failed("e")),
            Action::StopWithToast("e")
        );
    }

    #[test]
    fn exact_separator_queues_the_join() {
        assert_eq!(
            run(SignalShape::DeleteExactSeparator, Outcome::BoundaryKey("k")),
            Action::StopQueueJoin("k")
        );
        assert_eq!(
            run(SignalShape::DeleteExactSeparator, Outcome::Failed("e")),
            Action::StopWithToast("e")
        );
    }

    #[test]
    fn deletion_across_chapters_is_replayed_per_chapter() {
        assert_eq!(
            run(SignalShape::DeleteAcrossChapters, Outcome::Applied),
            Action::StopReplayPerChapter
        );
        assert_eq!(
            run(SignalShape::DeleteAcrossChapters, Outcome::Failed("e")),
            Action::StopWithToast("e")
        );
    }

    #[test]
    fn a_boundary_key_for_any_other_shape_is_stopped() {
        assert_eq!(
            run(SignalShape::InsertInChapter, Outcome::BoundaryKey("k")),
            Action::Stop
        );
        assert_eq!(
            run(SignalShape::DeleteInChapter, Outcome::BoundaryKey("k")),
            Action::Stop
        );
    }

    #[test]
    fn text_needing_sanitising_is_replayed_as_paste() {
        for outcome in [Outcome::Applied, Outcome::Unchanged, Outcome::Failed("e")] {
            assert_eq!(
                run(SignalShape::InsertNeedingSanitising, outcome),
                Action::StopReplayAsPaste
            );
        }
    }

    #[test]
    fn applying_returns_at_once_for_every_row() {
        let state = BridgeState {
            applying: true,
            refused: true,
        };
        for shape in ALL_SHAPES {
            assert_eq!(decide(state, shape, Outcome::Applied), Action::Return);
        }
    }

    #[test]
    fn refused_action_stops_every_later_signal() {
        let state = BridgeState {
            applying: false,
            refused: true,
        };
        for shape in ALL_SHAPES {
            for outcome in [
                Outcome::Applied,
                Outcome::BoundaryKey("k"),
                Outcome::Failed("e"),
            ] {
                assert_eq!(decide(state, shape, outcome), Action::Stop);
            }
        }
    }

    #[test]
    fn refusal_state_lasts_until_the_user_action_ends() {
        let mut state = BridgeState::default();
        assert!(!state.refused);
        state.refuse();
        assert!(state.refused);
        state.end_user_action();
        assert!(!state.refused);
    }

    const SEPARATORS: [usize; 2] = [5, 12];

    #[test]
    fn range_of_one_separator_is_exact() {
        assert_eq!(
            classify_deletion(5, 6, &SEPARATORS),
            SignalShape::DeleteExactSeparator
        );
        assert_eq!(
            classify_deletion(12, 13, &SEPARATORS),
            SignalShape::DeleteExactSeparator
        );
    }

    #[test]
    fn range_with_separator_and_text_crosses_chapters() {
        assert_eq!(
            classify_deletion(4, 6, &SEPARATORS),
            SignalShape::DeleteAcrossChapters
        );
        assert_eq!(
            classify_deletion(5, 7, &SEPARATORS),
            SignalShape::DeleteAcrossChapters
        );
        assert_eq!(
            classify_deletion(3, 14, &SEPARATORS),
            SignalShape::DeleteAcrossChapters
        );
    }

    #[test]
    fn range_without_separator_stays_in_a_chapter() {
        assert_eq!(
            classify_deletion(0, 5, &SEPARATORS),
            SignalShape::DeleteInChapter
        );
        assert_eq!(
            classify_deletion(6, 12, &SEPARATORS),
            SignalShape::DeleteInChapter
        );
    }

    #[test]
    fn one_chapter_book_never_has_a_boundary_key() {
        for end in 1..40 {
            assert_eq!(classify_deletion(0, end, &[]), SignalShape::DeleteInChapter);
        }
    }

    #[test]
    fn key_follows_the_caret_side() {
        assert_eq!(boundary_key_side(5, 6, 6), Some(BoundarySide::Backspace));
        assert_eq!(boundary_key_side(5, 6, 5), Some(BoundarySide::Delete));
        assert_eq!(boundary_key_side(5, 6, 9), None);
    }

    const ALL_SHAPES: [SignalShape; 5] = [
        SignalShape::InsertInChapter,
        SignalShape::InsertNeedingSanitising,
        SignalShape::DeleteInChapter,
        SignalShape::DeleteExactSeparator,
        SignalShape::DeleteAcrossChapters,
    ];
}
