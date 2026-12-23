//! Corner status: position, words and save state.
//!
//! The text model and the placement rule of the two corner labels (FR-52,
//! FR-56; bible 6.2). Chapter and position sit at the bottom left; the total
//! word count and the save state at the bottom right. The model holds no GTK
//! type and no clock, so the tests need no display. The labels are shown as a
//! polite live region: the presenter announces only what [`announcement`]
//! returns (a save error, at once) and reads the counts on request.

// The window composition arrives in a later M6 task; until then only the tests
// call this module.
#![allow(dead_code)]

use gettextrs::{gettext, ngettext, pgettext};
use stesura_core::editing_session::FlushState;

/// Width in sp below which both labels move into the header subtitle
/// (`breakpoint.compact`, bible section 5).
const COMPACT_BREAKPOINT_SP: u32 = 600;

/// Digits per group of the total word count.
const DIGIT_GROUP: usize = 3;

/// What the right corner says about durability.
///
/// `Dirty` and a flush in flight are both "Saving": the author needs to know
/// only whether the text is on disk, not which stage the write is in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SaveState {
    /// Every edit is durable.
    Saved,
    /// Edits wait for a flush, or one is running.
    Saving,
    /// The last flush failed; the save banner carries the detail.
    NotSaved,
}

impl From<&FlushState> for SaveState {
    fn from(state: &FlushState) -> Self {
        match state {
            FlushState::Clean => SaveState::Saved,
            FlushState::Dirty => SaveState::Saving,
            FlushState::Failed(_) => SaveState::NotSaved,
        }
    }
}

impl SaveState {
    /// The translated word for this state.
    pub(super) fn label(self) -> String {
        match self {
            SaveState::Saved => pgettext("corner status", "Saved"),
            SaveState::Saving => pgettext("corner status", "Saving"),
            SaveState::NotSaved => pgettext("corner status", "Not saved"),
        }
    }
}

/// Where a corner label is shown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Placement {
    /// On the desk, in `page.ink-muted`, never over the sheet.
    Desk,
    /// In the footer of the open pane on its side, above a 1 px separator.
    PaneFooter,
    /// In the header subtitle, below `breakpoint.compact`.
    HeaderSubtitle,
}

/// Places the label of one corner.
///
/// * `width_sp`: the window width in sp.
/// * `pane_open`: whether the pane on this corner's side (BOOK at the left,
///   MARGIN at the right) is open.
///
/// Below 600 sp the subtitle wins over the pane footer, because a pane there
/// overlays the page and the label would be hidden with it.
pub(super) fn placement(width_sp: u32, pane_open: bool) -> Placement {
    if width_sp < COMPACT_BREAKPOINT_SP {
        return Placement::HeaderSubtitle;
    }
    if pane_open {
        return Placement::PaneFooter;
    }
    Placement::Desk
}

/// The two corner labels, already translated.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct CornerText {
    /// Chapter and position, bottom left.
    pub(super) left: String,
    /// Total words and save state, bottom right.
    pub(super) right: String,
}

impl CornerText {
    /// Builds both labels.
    ///
    /// * `chapter`: the title of the caret's chapter, `None` when untitled.
    /// * `position`: the caret's line position within the chapter.
    /// * `total_words`: the words of the whole book.
    /// * `state`: the durability of the text.
    pub(super) fn new(
        chapter: Option<&str>,
        position: usize,
        total_words: u64,
        state: SaveState,
    ) -> Self {
        let chapter = match chapter {
            Some(title) => title.to_owned(),
            None => gettext("Untitled chapter"),
        };
        let left = pgettext("corner status", "{chapter} \u{b7} {position}")
            .replace("{chapter}", &chapter)
            .replace("{position}", &position.to_string());
        let right = pgettext("corner status", "{words} \u{b7} {state}")
            .replace("{words}", &words_label(total_words))
            .replace("{state}", &state.label());
        CornerText { left, right }
    }

    /// Both labels in one line for the header subtitle.
    pub(super) fn subtitle(&self) -> String {
        pgettext("corner status", "{left} \u{b7} {right}")
            .replace("{left}", &self.left)
            .replace("{right}", &self.right)
    }
}

/// "1,204 words", with the plural form of the active language.
fn words_label(words: u64) -> String {
    // Plural selection only needs the count modulo what the catalogs test.
    let plural_count = u32::try_from(words).unwrap_or(u32::MAX);
    ngettext("{count} word", "{count} words", plural_count).replace("{count}", &grouped(words))
}

/// Formats `value` with the translated thousands separator.
fn grouped(value: u64) -> String {
    let separator = pgettext("thousands separator", ",");
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / DIGIT_GROUP);
    // Walk the digits left to right; a separator goes before every digit whose
    // distance from the end is a multiple of the group size (except the first).
    for (index, digit) in digits.chars().enumerate() {
        let from_end = digits.len() - index;
        if index > 0 && from_end.is_multiple_of(DIGIT_GROUP) {
            out.push_str(&separator);
        }
        out.push(digit);
    }
    out
}

/// The text the live region announces when the save state changes.
///
/// A save error is announced at once; every other change, and the counts, are
/// silent and read only on request (bible 6.2). Leaving or repeating
/// `NotSaved` announces nothing.
pub(super) fn announcement(previous: SaveState, current: SaveState) -> Option<String> {
    if current == SaveState::NotSaved && previous != SaveState::NotSaved {
        return Some(current.label());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::editing_session::{FlushState, StorageFailure};

    fn text(state: SaveState) -> CornerText {
        CornerText::new(Some("Arrival"), 3, 150_000, state)
    }

    #[test]
    fn saved_state_gives_both_corners() {
        let corner = text(SaveState::Saved);
        assert_eq!(corner.left, "Arrival \u{b7} 3");
        assert_eq!(corner.right, "150,000 words \u{b7} Saved");
    }

    #[test]
    fn failed_state_reads_not_saved() {
        assert_eq!(
            text(SaveState::NotSaved).right,
            "150,000 words \u{b7} Not saved"
        );
    }

    #[test]
    fn dirty_state_reads_saving() {
        assert_eq!(text(SaveState::Saving).right, "150,000 words \u{b7} Saving");
    }

    #[test]
    fn flush_state_maps_to_save_state() {
        assert_eq!(SaveState::from(&FlushState::Clean), SaveState::Saved);
        assert_eq!(SaveState::from(&FlushState::Dirty), SaveState::Saving);
        let failed = FlushState::Failed(StorageFailure::ExternalChange);
        assert_eq!(SaveState::from(&failed), SaveState::NotSaved);
    }

    #[test]
    fn words_use_plural_forms_for_zero_one_and_two() {
        let words = |n| CornerText::new(Some("A"), 1, n, SaveState::Saved).right;
        assert_eq!(words(0), "0 words \u{b7} Saved");
        assert_eq!(words(1), "1 word \u{b7} Saved");
        assert_eq!(words(2), "2 words \u{b7} Saved");
        assert_eq!(words(1_204), "1,204 words \u{b7} Saved");
    }

    #[test]
    fn untitled_chapter_has_a_name() {
        let corner = CornerText::new(None, 1, 0, SaveState::Saved);
        assert_eq!(corner.left, "Untitled chapter \u{b7} 1");
    }

    #[test]
    fn placement_is_desk_when_the_pane_is_closed() {
        assert_eq!(placement(1000, false), Placement::Desk);
    }

    #[test]
    fn placement_is_pane_footer_when_the_pane_is_open() {
        assert_eq!(placement(1000, true), Placement::PaneFooter);
        assert_eq!(placement(650, true), Placement::PaneFooter);
    }

    #[test]
    fn placement_is_header_subtitle_below_600_sp() {
        assert_eq!(placement(600, false), Placement::Desk);
        assert_eq!(placement(599, false), Placement::HeaderSubtitle);
        assert_eq!(placement(599, true), Placement::HeaderSubtitle);
        assert_eq!(placement(360, false), Placement::HeaderSubtitle);
    }

    #[test]
    fn subtitle_joins_both_corners() {
        let corner = text(SaveState::Saved);
        assert_eq!(
            corner.subtitle(),
            "Arrival \u{b7} 3 \u{b7} 150,000 words \u{b7} Saved"
        );
    }

    #[test]
    fn a_save_error_announces_at_once_and_counts_do_not() {
        use SaveState::*;
        assert_eq!(announcement(Saved, NotSaved).as_deref(), Some("Not saved"));
        assert_eq!(announcement(Saving, NotSaved).as_deref(), Some("Not saved"));
        assert_eq!(announcement(NotSaved, NotSaved), None);
        assert_eq!(announcement(Saved, Saving), None);
        assert_eq!(announcement(Saving, Saved), None);
        assert_eq!(announcement(NotSaved, Saved), None);
    }
}
