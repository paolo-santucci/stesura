//! Enter press state machine (pure).
//!
//! The page's capture-phase key controller feeds each Enter press to
//! [`EnterGesture`], which answers what the press must do: a plain paragraph
//! break, the end of a stanza, a scene break, or a new chapter. Three presses
//! in a row on the empty paragraph each press just made walk the gesture
//! forward; anything else restarts it (spec 5.1.8, M6D-14, OQ-M6-07, OQ-M6-08).
//!
//! The module holds no GTK item. The caller reads the caret, the paragraph
//! context and a monotonic clock, so every rule here is unit-testable.

use std::time::Duration;
use stesura_core::manuscript::Position;

/// Longest pause between two presses that still counts as one gesture.
///
/// Equal to the core's grouping pause, so a gesture never spans two Undo
/// groups of typing.
const GESTURE_GAP: Duration = Duration::from_millis(1000);

/// Most scalars the caret may advance between two presses of one gesture: the
/// scene break atom plus the paragraph break that follows it.
const MAX_CARET_ADVANCE: usize = 2;

/// What surrounds the caret when Enter is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EnterContext {
    /// A body paragraph; `empty` is true when it holds no text.
    Paragraph { empty: bool },
    /// The caret is at the end of a stanza line.
    StanzaLineEnd,
    /// The caret is inside a stanza line, before its end.
    StanzaMidLine,
    /// The caret is on the empty paragraph right after a scene break.
    AfterSceneBreak,
}

/// What the Enter press must do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EnterAction {
    /// Let GTK insert the line feed (the normal typing path).
    Newline,
    /// Call `end_stanza` at the end of a stanza line.
    EndStanza,
    /// Turn the empty paragraph into a scene break.
    SceneBreak,
    /// Turn the scene break into a new chapter that starts after it.
    ChapterFromBreak,
}

/// How the key controller routes an Enter key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EnterRoute {
    /// An input-method composition is active: propagate the key to the input
    /// method, call nothing and change no state (FR-41, EC-36).
    PropagateToInputMethod,
    /// Feed the press to [`EnterGesture::press`].
    Count,
}

/// Decides whether an Enter key reaches the gesture at all.
pub(super) fn route(preedit_active: bool) -> EnterRoute {
    if preedit_active {
        return EnterRoute::PropagateToInputMethod;
    }
    EnterRoute::Count
}

/// How many presses of the gesture have been counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The last press made an empty paragraph (or stanza end): a second
    /// press on it is a scene break.
    EmptyParagraphMade,
    /// The last press made a scene break: a press right after it makes a chapter.
    SceneBreakMade,
}

#[derive(Clone, Copy, Debug)]
struct Last {
    at: Position,
    now: Duration,
    stage: Stage,
}

/// Counts consecutive Enter presses; one instance per page.
#[derive(Debug, Default)]
pub(super) struct EnterGesture {
    last: Option<Last>,
}

impl EnterGesture {
    /// Answers one Enter press and advances the count.
    ///
    /// `at` is the caret before the press and `now` a monotonic time. The
    /// gesture continues only when the press comes within [`GESTURE_GAP`] of
    /// the previous one, in the same chapter, with the caret at or a little
    /// after the previous position, and on the context the previous press
    /// produced. Any other press restarts the count and is answered with
    /// `Newline` (or `EndStanza` at a stanza line end).
    ///
    /// The count is cleared after `ChapterFromBreak`, so a fourth press is a
    /// plain paragraph.
    pub(super) fn press(
        &mut self,
        at: Position,
        context: EnterContext,
        now: Duration,
    ) -> EnterAction {
        let stage = self.continuing_stage(at, now);
        match (stage, context) {
            (Some(Stage::EmptyParagraphMade), EnterContext::Paragraph { empty: true }) => {
                self.last = Some(Last {
                    at,
                    now,
                    stage: Stage::SceneBreakMade,
                });
                EnterAction::SceneBreak
            }
            (Some(Stage::SceneBreakMade), EnterContext::AfterSceneBreak) => {
                self.last = None;
                EnterAction::ChapterFromBreak
            }
            (_, EnterContext::StanzaLineEnd) => {
                self.last = Some(Last {
                    at,
                    now,
                    stage: Stage::EmptyParagraphMade,
                });
                EnterAction::EndStanza
            }
            (_, _) => {
                self.last = Some(Last {
                    at,
                    now,
                    stage: Stage::EmptyParagraphMade,
                });
                EnterAction::Newline
            }
        }
    }

    /// Forgets the count: any other key, a caret move, an edit from another
    /// source or a started composition.
    pub(super) fn reset(&mut self) {
        self.last = None;
    }

    /// The stage the previous press left, if this press still belongs to it.
    fn continuing_stage(&self, at: Position, now: Duration) -> Option<Stage> {
        let last = self.last?;
        let paused = now.saturating_sub(last.now) > GESTURE_GAP;
        let same_chapter = at.chapter == last.at.chapter;
        let moved_forward =
            at.offset >= last.at.offset && at.offset - last.at.offset <= MAX_CARET_ADVANCE;
        if paused || !same_chapter || !moved_forward {
            return None;
        }
        Some(last.stage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn pos(chapter: Uuid, offset: usize) -> Position {
        Position { chapter, offset }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    const FILLED: EnterContext = EnterContext::Paragraph { empty: false };
    const EMPTY: EnterContext = EnterContext::Paragraph { empty: true };

    /// Runs the full three-press sequence from t0 = 0 and returns the gesture.
    fn after_first_press(c: Uuid) -> EnterGesture {
        let mut g = EnterGesture::default();
        assert_eq!(g.press(pos(c, 5), FILLED, ms(0)), EnterAction::Newline);
        g
    }

    #[test]
    fn three_presses_walk_newline_scene_break_chapter() {
        let c = Uuid::from_u128(1);
        let mut g = EnterGesture::default();
        assert_eq!(g.press(pos(c, 5), FILLED, ms(0)), EnterAction::Newline);
        assert_eq!(g.press(pos(c, 6), EMPTY, ms(100)), EnterAction::SceneBreak);
        assert_eq!(
            g.press(pos(c, 7), EnterContext::AfterSceneBreak, ms(200)),
            EnterAction::ChapterFromBreak
        );
    }

    #[test]
    fn presses_on_an_empty_paragraph_follow_the_same_order() {
        let c = Uuid::from_u128(1);
        let mut g = EnterGesture::default();
        assert_eq!(g.press(pos(c, 0), EMPTY, ms(0)), EnterAction::Newline);
        assert_eq!(g.press(pos(c, 1), EMPTY, ms(10)), EnterAction::SceneBreak);
        assert_eq!(
            g.press(pos(c, 2), EnterContext::AfterSceneBreak, ms(20)),
            EnterAction::ChapterFromBreak
        );
    }

    #[test]
    fn fourth_press_after_the_chapter_is_a_newline() {
        let c = Uuid::from_u128(1);
        let mut g = EnterGesture::default();
        g.press(pos(c, 5), FILLED, ms(0));
        g.press(pos(c, 6), EMPTY, ms(100));
        g.press(pos(c, 7), EnterContext::AfterSceneBreak, ms(200));
        assert_eq!(g.press(pos(c, 0), EMPTY, ms(300)), EnterAction::Newline);
    }

    #[test]
    fn reset_restarts_the_count() {
        let c = Uuid::from_u128(1);
        let mut g = after_first_press(c);
        g.reset();
        assert_eq!(g.press(pos(c, 6), EMPTY, ms(100)), EnterAction::Newline);
    }

    #[test]
    fn pause_beyond_the_gap_restarts_the_count() {
        let c = Uuid::from_u128(1);
        let mut g = after_first_press(c);
        assert_eq!(g.press(pos(c, 6), EMPTY, ms(3000)), EnterAction::Newline);
    }

    #[test]
    fn pause_exactly_at_the_gap_still_continues() {
        let c = Uuid::from_u128(1);
        let mut g = after_first_press(c);
        assert_eq!(g.press(pos(c, 6), EMPTY, ms(1000)), EnterAction::SceneBreak);
    }

    #[test]
    fn other_chapter_or_backward_or_far_caret_restarts_the_count() {
        let c = Uuid::from_u128(1);
        let other = Uuid::from_u128(2);
        let mut g = after_first_press(c);
        assert_eq!(g.press(pos(other, 6), EMPTY, ms(10)), EnterAction::Newline);
        let mut g = after_first_press(c);
        assert_eq!(g.press(pos(c, 4), EMPTY, ms(10)), EnterAction::Newline);
        let mut g = after_first_press(c);
        assert_eq!(g.press(pos(c, 40), EMPTY, ms(10)), EnterAction::Newline);
    }

    #[test]
    fn non_empty_second_press_does_not_start_a_scene_break() {
        let c = Uuid::from_u128(1);
        let mut g = after_first_press(c);
        assert_eq!(g.press(pos(c, 6), FILLED, ms(10)), EnterAction::Newline);
        assert_eq!(g.press(pos(c, 7), EMPTY, ms(20)), EnterAction::SceneBreak);
    }

    #[test]
    fn after_scene_break_without_the_second_press_is_a_newline() {
        let c = Uuid::from_u128(1);
        let mut g = EnterGesture::default();
        assert_eq!(
            g.press(pos(c, 3), EnterContext::AfterSceneBreak, ms(0)),
            EnterAction::Newline
        );
        let mut g = after_first_press(c);
        assert_eq!(
            g.press(pos(c, 6), EnterContext::AfterSceneBreak, ms(10)),
            EnterAction::Newline
        );
    }

    #[test]
    fn stanza_line_end_ends_the_stanza_and_mid_line_splits() {
        let c = Uuid::from_u128(1);
        let mut g = EnterGesture::default();
        assert_eq!(
            g.press(pos(c, 5), EnterContext::StanzaLineEnd, ms(0)),
            EnterAction::EndStanza
        );
        let mut g = EnterGesture::default();
        assert_eq!(
            g.press(pos(c, 5), EnterContext::StanzaMidLine, ms(0)),
            EnterAction::Newline
        );
    }

    #[test]
    fn preedit_routes_to_the_input_method_without_counting() {
        let c = Uuid::from_u128(1);
        assert_eq!(route(true), EnterRoute::PropagateToInputMethod);
        assert_eq!(route(false), EnterRoute::Count);
        // A preedit Enter never reaches `press`, so the count is unchanged:
        // the next counted Enter is still the second.
        let mut g = after_first_press(c);
        if route(true) == EnterRoute::Count {
            g.press(pos(c, 6), EMPTY, ms(20));
        }
        assert_eq!(g.press(pos(c, 6), EMPTY, ms(30)), EnterAction::SceneBreak);
    }
}
