//! Pure rule deciding whether an edit extends the open group or closes it.
//!
//! This is the grouping policy M5D-05. It reads no clock and no global: the
//! time of every edit is an argument, so the rule is deterministic and testable
//! without sleeping. The session keeps the open group's shape, asks
//! [`decide`] for each new edit, and opens a new group from the edit's own
//! [`EditShape::group_kind`] when the answer is [`Decision::Close`].
//!
//! Rules, in the order they are checked:
//!
//! - an edit of the kind of its own group `Single` (a paste, a replacement
//!   holding a line feed, typing over a non-empty selection, a deletion of
//!   more than one scalar) never joins a group, and nothing joins it;
//! - the kinds must match, and a deletion run must keep its direction
//!   (Backspace then Delete at the same caret do not coalesce);
//! - fewer than [`GROUP_PAUSE`] must have passed since the previous edit, so
//!   a pause of exactly 1000 ms closes the group;
//! - the edit must be in the same chapter and contiguous with the group's
//!   caret, counted in Unicode scalars;
//! - a typing group whose last scalar was whitespace has just ended a word,
//!   so the next typing edit opens a new group. The whitespace scalar itself
//!   joined the group that it ended.

#![allow(dead_code)] // Wired into the session by a later M5 task.

use crate::manuscript::Position;
use std::time::Duration;

/// Pause that closes a group: an edit that follows the previous one by this
/// long or more starts a new group (OQ-M5-04, inclusive boundary).
pub(super) const GROUP_PAUSE: Duration = Duration::from_millis(1000);

/// What the user did, as reported by the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EditIntent {
    /// Typed or committed text.
    Typing,
    /// Text inserted by a paste.
    Paste,
    /// Deletion of the text before the caret.
    Backspace,
    /// Deletion of the text after the caret.
    Delete,
}

/// Direction of a run of single-scalar deletions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DeletionDirection {
    Backspace,
    Delete,
}

/// Kind of a group. Only `Typing` and `Deletion` groups can grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GroupKind {
    Typing,
    Deletion(DeletionDirection),
    /// A group of its own: nothing is added to it.
    Single,
}

/// Shape of the open group, kept by the session between edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct OpenGroup {
    pub kind: GroupKind,
    /// Caret after the last edit of the group.
    pub caret: Position,
    /// Time of the last edit of the group.
    pub last_edit_at: Duration,
    /// Whether the last scalar typed into the group was whitespace.
    pub ends_word: bool,
}

/// Shape of a new edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EditShape<'a> {
    pub intent: EditIntent,
    /// Start of the replaced range. For a Backspace this is the scalar that
    /// is removed, one before the caret.
    pub start: Position,
    /// Time of the edit, on the same timeline as [`OpenGroup::last_edit_at`].
    pub at: Duration,
    pub replacement: &'a str,
    /// Number of Unicode scalars the edit removes.
    pub deleted_scalars: usize,
    pub selection_non_empty: bool,
}

/// Answer of [`decide`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Extend,
    Close,
}

impl EditShape<'_> {
    /// Kind of the group this edit opens when it does not extend the open one.
    pub(super) fn group_kind(&self) -> GroupKind {
        match self.intent {
            EditIntent::Paste => GroupKind::Single,
            EditIntent::Typing if self.selection_non_empty || self.replacement.contains('\n') => {
                GroupKind::Single
            }
            EditIntent::Typing => GroupKind::Typing,
            EditIntent::Backspace | EditIntent::Delete
                if self.deleted_scalars != 1 || !self.replacement.is_empty() =>
            {
                GroupKind::Single
            }
            EditIntent::Backspace => GroupKind::Deletion(DeletionDirection::Backspace),
            EditIntent::Delete => GroupKind::Deletion(DeletionDirection::Delete),
        }
    }
}

/// Whether the last scalar of `text` is whitespace, that is whether typing
/// it ended a word. Any Unicode whitespace counts, including U+00A0 and
/// U+3000; punctuation does not (OQ-M5-23).
pub(super) fn ends_word(text: &str) -> bool {
    text.chars().next_back().is_some_and(char::is_whitespace)
}

/// Decides whether `edit` extends `open` or closes it.
///
/// An edit whose time precedes the group's last edit counts as no pause.
/// A group whose kind is [`GroupKind::Single`] is never extended.
pub(super) fn decide(open: &OpenGroup, edit: &EditShape<'_>) -> Decision {
    let kind = edit.group_kind();
    if kind == GroupKind::Single || kind != open.kind {
        return Decision::Close;
    }
    if edit.at.saturating_sub(open.last_edit_at) >= GROUP_PAUSE {
        return Decision::Close;
    }
    if edit.start.chapter != open.caret.chapter {
        return Decision::Close;
    }
    // A Backspace removes the scalar before the caret, so its range starts
    // one scalar earlier than the group's caret; typing and Delete start at it.
    let expected_start = match kind {
        GroupKind::Deletion(DeletionDirection::Backspace) => open.caret.offset.checked_sub(1),
        _ => Some(open.caret.offset),
    };
    if expected_start != Some(edit.start.offset) {
        return Decision::Close;
    }
    if kind == GroupKind::Typing && open.ends_word {
        return Decision::Close;
    }
    Decision::Extend
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    const CHAPTER: Uuid = Uuid::from_u128(1);
    const OTHER_CHAPTER: Uuid = Uuid::from_u128(2);

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn at(offset: usize) -> Position {
        Position {
            chapter: CHAPTER,
            offset,
        }
    }

    fn typing_group(caret: usize, last_ms: u64, text: &str) -> OpenGroup {
        OpenGroup {
            kind: GroupKind::Typing,
            caret: at(caret),
            last_edit_at: ms(last_ms),
            ends_word: ends_word(text),
        }
    }

    fn typed(text: &str, start: usize, time_ms: u64) -> EditShape<'_> {
        EditShape {
            intent: EditIntent::Typing,
            start: at(start),
            at: ms(time_ms),
            replacement: text,
            deleted_scalars: 0,
            selection_non_empty: false,
        }
    }

    fn deletion(intent: EditIntent, start: usize, time_ms: u64) -> EditShape<'static> {
        EditShape {
            intent,
            start: at(start),
            at: ms(time_ms),
            replacement: "",
            deleted_scalars: 1,
            selection_non_empty: false,
        }
    }

    /// Feeds `edits` through the rule the way the session does and returns
    /// the text of each group, so a test reads like the user story.
    fn typing_groups(edits: &[(&str, u64)]) -> Vec<String> {
        let mut groups: Vec<String> = Vec::new();
        let mut open: Option<OpenGroup> = None;
        let mut offset = 0;
        for (text, time_ms) in edits {
            let edit = typed(text, offset, *time_ms);
            offset += text.chars().count();
            let extends = open.is_some_and(|group| decide(&group, &edit) == Decision::Extend);
            if extends {
                groups
                    .last_mut()
                    .expect("an open group has text")
                    .push_str(text);
            } else {
                groups.push((*text).to_owned());
            }
            open = Some(OpenGroup {
                kind: edit.group_kind(),
                caret: at(offset),
                last_edit_at: edit.at,
                ends_word: ends_word(text),
            });
        }
        groups
    }

    #[test]
    fn typing_extends_below_the_pause_and_closes_at_it() {
        let cases = [
            (0, Decision::Extend),
            (999, Decision::Extend),
            (1000, Decision::Close),
            (1001, Decision::Close),
        ];
        for (gap_ms, expected) in cases {
            let decision = decide(&typing_group(1, 0, "a"), &typed("b", 1, gap_ms));
            assert_eq!(decision, expected, "gap of {gap_ms} ms");
        }
    }

    #[test]
    fn a_non_contiguous_caret_closes() {
        let open = typing_group(5, 0, "a");
        for start in [4, 6] {
            assert_eq!(decide(&open, &typed("b", start, 10)), Decision::Close);
        }
        let other_chapter = EditShape {
            start: Position {
                chapter: OTHER_CHAPTER,
                offset: 5,
            },
            ..typed("b", 5, 10)
        };
        assert_eq!(decide(&open, &other_chapter), Decision::Close);
    }

    #[test]
    fn a_change_of_kind_closes_even_without_a_pause() {
        let typing = typing_group(5, 0, "a");
        let backspace = deletion(EditIntent::Backspace, 4, 0);
        assert_eq!(decide(&typing, &backspace), Decision::Close);
        let deleting = OpenGroup {
            kind: GroupKind::Deletion(DeletionDirection::Backspace),
            caret: at(4),
            last_edit_at: ms(0),
            ends_word: false,
        };
        assert_eq!(decide(&deleting, &typed("a", 4, 0)), Decision::Close);
    }

    #[test]
    fn whitespace_joins_the_group_and_the_next_scalar_opens_a_new_one() {
        let groups = typing_groups(&[("a", 0), ("b", 10), (" ", 20), ("c", 30), ("d", 40)]);
        assert_eq!(groups, ["ab ", "cd"]);
    }

    #[test]
    fn any_unicode_whitespace_ends_a_word_and_punctuation_does_not() {
        for ender in [" ", "\t", "\u{a0}", "\u{3000}"] {
            let groups = typing_groups(&[("a", 0), (ender, 10), ("b", 20)]);
            assert_eq!(groups, [format!("a{ender}"), "b".to_owned()], "{ender:?}");
        }
        let groups = typing_groups(&[("a", 0), (",", 10), ("b", 20)]);
        assert_eq!(groups, ["a,b"]);
    }

    #[test]
    fn a_line_feed_a_paste_and_a_selection_overwrite_are_groups_of_their_own() {
        let single_edits = [
            typed("x\ny", 1, 0),
            EditShape {
                intent: EditIntent::Paste,
                ..typed("p", 1, 0)
            },
            EditShape {
                selection_non_empty: true,
                deleted_scalars: 3,
                ..typed("s", 1, 0)
            },
        ];
        for edit in single_edits {
            assert_eq!(edit.group_kind(), GroupKind::Single, "{edit:?}");
            assert_eq!(decide(&typing_group(1, 0, "a"), &edit), Decision::Close);
            let single = OpenGroup {
                kind: GroupKind::Single,
                caret: at(2),
                last_edit_at: ms(0),
                ends_word: false,
            };
            assert_eq!(decide(&single, &typed("n", 2, 0)), Decision::Close);
        }
    }

    #[test]
    fn a_run_of_backspaces_is_one_deletion_group_and_typing_afterwards_closes() {
        let mut group = OpenGroup {
            kind: GroupKind::Deletion(DeletionDirection::Backspace),
            caret: at(100),
            last_edit_at: ms(0),
            ends_word: false,
        };
        for step in 1..=30u64 {
            let start = 100 - usize::try_from(step).expect("small step");
            let edit = deletion(EditIntent::Backspace, start, step * 100);
            assert_eq!(decide(&group, &edit), Decision::Extend, "backspace {step}");
            group.caret = at(start);
            group.last_edit_at = edit.at;
        }
        assert_eq!(decide(&group, &typed("a", 70, 3100)), Decision::Close);
    }

    #[test]
    fn a_run_of_deletes_extends_at_the_same_caret() {
        let group = OpenGroup {
            kind: GroupKind::Deletion(DeletionDirection::Delete),
            caret: at(10),
            last_edit_at: ms(0),
            ends_word: false,
        };
        assert_eq!(
            decide(&group, &deletion(EditIntent::Delete, 10, 50)),
            Decision::Extend
        );
    }

    #[test]
    fn deletions_that_do_not_coalesce_close() {
        let backspaced = OpenGroup {
            kind: GroupKind::Deletion(DeletionDirection::Backspace),
            caret: at(9),
            last_edit_at: ms(0),
            ends_word: false,
        };
        let delete_at_caret = deletion(EditIntent::Delete, 9, 10);
        assert_eq!(decide(&backspaced, &delete_at_caret), Decision::Close);
        let paused = deletion(EditIntent::Backspace, 8, 1000);
        assert_eq!(decide(&backspaced, &paused), Decision::Close);
        let range = EditShape {
            deleted_scalars: 2,
            ..deletion(EditIntent::Backspace, 7, 10)
        };
        assert_eq!(range.group_kind(), GroupKind::Single);
        assert_eq!(decide(&backspaced, &range), Decision::Close);
    }

    #[test]
    fn contiguity_is_counted_in_unicode_scalars() {
        let emoji = "\u{1F600}";
        let open = typing_group(1, 0, emoji);
        assert_eq!(decide(&open, &typed("a", 1, 10)), Decision::Extend);
        // A UTF-16 or byte offset would put the next scalar elsewhere.
        for wrong in [2, 4] {
            assert_eq!(decide(&open, &typed("a", wrong, 10)), Decision::Close);
        }
    }

    #[test]
    fn the_rule_is_deterministic_across_calls_and_threads() {
        let open = typing_group(1, 0, "a");
        let edit = typed("b", 1, 500);
        let expected = decide(&open, &edit);
        std::thread::scope(|scope| {
            let handle = scope.spawn(|| decide(&open, &edit));
            assert_eq!(handle.join().expect("no panic"), expected);
        });
        assert_eq!(decide(&open, &edit), expected);
    }
}
