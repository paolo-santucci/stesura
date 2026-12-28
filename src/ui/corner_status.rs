//! Corner status: position, words and save state.
//!
//! The text model and the placement rule of the two corner labels (FR-52,
//! FR-56; bible 6.2). Chapter and position sit at the bottom left; the total
//! word count and the save state at the bottom right. The model holds no GTK
//! type and no clock, so the tests need no display. The labels are shown as a
//! polite live region: the presenter announces only what [`announcement`]
//! returns (a save error, at once) and reads the counts on request.

use gettextrs::{ngettext, pgettext};
use stesura_core::editing_session::FlushState;
use stesura_core::page_kind::PageRole;

use super::chapter_label;

/// Width in sp below which both labels move into the header subtitle
/// (`breakpoint.compact`, bible section 5). The only definition: the window
/// builds its breakpoint from it.
pub(super) const COMPACT_BREAKPOINT_SP: u32 = 600;

/// Distance of the desk labels from the window edge (bible 5 `space.unit`
/// steps). It also bounds the full right label: it needs that distance on
/// both of its sides ([`corner_form`]).
pub(super) const DESK_LABEL_MARGIN: i32 = 12;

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

/// How much of the right label the desk shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CornerForm {
    /// Total words and save state.
    Full,
    /// The save state alone (bible 6.2), when the desk margin is too narrow.
    Short,
}

/// Chooses the form of the right desk label.
///
/// * `desk_margin_px`: the free desk width at the right of the visible sheet.
/// * `full_label_px`: the text width of the full label.
///
/// The label is shown in full only when the margin holds it and
/// [`DESK_LABEL_MARGIN`] on each side; a margin exactly that wide still
/// keeps the full form, one pixel less gives the short one. The sum is
/// taken in 64 bits so that no input overflows.
pub(super) fn corner_form(desk_margin_px: i32, full_label_px: i32) -> CornerForm {
    let needed = i64::from(full_label_px) + 2 * i64::from(DESK_LABEL_MARGIN);
    if i64::from(desk_margin_px) < needed {
        return CornerForm::Short;
    }
    CornerForm::Full
}

/// Where the caret of a screenplay is and how long the screenplay is.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(
    not(feature = "screenplay"),
    allow(dead_code, reason = "only a screenplay has scenes and minutes")
)]
pub(super) struct ScriptStatus {
    /// The caret is on the title page.
    pub(super) on_title: bool,
    /// The scene of the caret, counted from one; `None` before the first.
    pub(super) scene: Option<usize>,
    pub(super) scenes: usize,
    /// The number of the page of the caret; `None` while it is not known.
    pub(super) page: Option<usize>,
    /// How many pages there are, each of which plays for a minute (GOA-04).
    pub(super) pages: usize,
}

/// The two corner labels, already translated.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct CornerText {
    /// The chapter alone, for the header subtitle, which has no room for more
    /// (mockup 27).
    pub(super) chapter: String,
    /// Chapter and position, bottom left.
    pub(super) left: String,
    /// Total words and save state, bottom right.
    pub(super) right: String,
    /// The right label at a narrow desk margin: the save state, after what a module
    /// says before the words. The book total is left out (bible 6.2).
    pub(super) right_short: String,
    /// Whether a module speaks before the words.
    has_lead: bool,
    /// The part of the right label whose figures are in bold (mockup 77); empty for
    /// none.
    strong: String,
}

impl CornerText {
    /// Builds both labels.
    ///
    /// * `page`: what the page of the caret is; a page without a number goes by its
    ///   name.
    /// * `percent`: how far into the page the caret is, 0 to 100.
    /// * `total_words`: the words of the whole book.
    /// * `state`: the durability of the text.
    pub(super) fn new(page: PageRole, percent: u8, total_words: u64, state: SaveState) -> Self {
        let chapter = match chapter_label::list_number(page) {
            Some(number) => {
                pgettext("corner status", "Ch. {number}").replace("{number}", &number.to_string())
            }
            None => chapter_label::name(page),
        };
        let left = pgettext("corner status", "{chapter} · {percent} %")
            .replace("{chapter}", &chapter)
            .replace("{percent}", &percent.to_string());
        let right = pgettext("corner status", "{words} · {state}")
            .replace("{words}", &words_label(total_words))
            .replace("{state}", &state.label());
        CornerText {
            chapter,
            left,
            right,
            right_short: state.label(),
            has_lead: false,
            strong: String::new(),
        }
    }

    /// Builds both labels for a screenplay: its scenes at the left, its pages and minutes
    /// at the right (mockups 77 and 80).
    #[cfg_attr(
        not(feature = "screenplay"),
        allow(dead_code, reason = "only a screenplay has scenes and minutes")
    )]
    pub(super) fn of_script(status: ScriptStatus, state: SaveState) -> Self {
        let plural = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
        let left = match status.scene {
            _ if status.on_title => pgettext("corner status", "Title page"),
            Some(scene) => pgettext("corner status", "Scene {scene} of {scenes}")
                .replace("{scene}", &scene.to_string())
                .replace("{scenes}", &status.scenes.to_string()),
            None => ngettext("{count} scene", "{count} scenes", plural(status.scenes))
                .replace("{count}", &status.scenes.to_string()),
        };
        let pages = match status.page.filter(|_| !status.on_title) {
            Some(page) => pgettext("corner status", "Page {page} of {pages}")
                .replace("{page}", &page.to_string())
                .replace("{pages}", &status.pages.to_string()),
            None => pages_label(status.pages),
        };
        let join = |first: &str, rest: &str| {
            pgettext("corner status", "{progress} · {rest}")
                .replace("{progress}", first)
                .replace("{rest}", rest)
        };
        let state = state.label();
        CornerText {
            chapter: left.clone(),
            left,
            right: join(&pages, &join(&minutes_label(status.pages), &state)),
            right_short: join(&pages, &state),
            has_lead: true,
            strong: pages,
        }
    }

    /// The bytes of the bold figures in `label`, one of the forms of the right label.
    pub(super) fn strong_figures(&self, label: &str) -> Vec<std::ops::Range<usize>> {
        let mut found: Vec<std::ops::Range<usize>> = Vec::new();
        let part = label.find(&self.strong).filter(|_| !self.strong.is_empty());
        let Some(start) = part else {
            return found;
        };
        // Digits side by side are one figure.
        let digits = self.strong.char_indices().filter(|(_, c)| c.is_numeric());
        for (at, digit) in digits {
            let own = start + at..start + at + digit.len_utf8();
            match found.last_mut().filter(|last| last.end == own.start) {
                Some(last) => last.end = own.end,
                None => found.push(own),
            }
        }
        found
    }

    /// Puts what a module says, such as `1,240 today`, before the right label in both
    /// of its forms (bible 6.2).
    pub(super) fn led_by(mut self, lead: &str) -> Self {
        let join = |rest: &str| {
            pgettext("corner status", "{progress} · {rest}")
                .replace("{progress}", lead)
                .replace("{rest}", rest)
        };
        self.right = join(&self.right);
        self.right_short = join(&self.right_short);
        self.has_lead = true;
        self
    }

    /// The chapter and the right label in one line for the header subtitle. After
    /// what a module says there is no room for the total (mockup 27).
    pub(super) fn subtitle(&self) -> String {
        let right = if self.has_lead {
            &self.right_short
        } else {
            &self.right
        };
        pgettext("corner status", "{chapter} · {right}")
            .replace("{chapter}", &self.chapter)
            .replace("{right}", right)
    }
}

/// "1,204 words", with the plural form of the active language.
pub(super) fn words_label(words: u64) -> String {
    // Plural selection only needs the count modulo what the catalogs test.
    let plural_count = u32::try_from(words).unwrap_or(u32::MAX);
    ngettext("{count} word", "{count} words", plural_count).replace("{count}", &grouped(words))
}

/// "8 pages", of a screenplay.
#[cfg_attr(
    not(feature = "screenplay"),
    allow(dead_code, reason = "only a screenplay counts its pages")
)]
pub(super) fn pages_label(pages: usize) -> String {
    let plural_count = u32::try_from(pages).unwrap_or(u32::MAX);
    ngettext("{count} page", "{count} pages", plural_count).replace("{count}", &pages.to_string())
}

/// "8 min", how long that many pages of a screenplay play.
#[cfg_attr(
    not(feature = "screenplay"),
    allow(dead_code, reason = "only a screenplay plays for some minutes")
)]
pub(super) fn minutes_label(pages: usize) -> String {
    pgettext("how long a screenplay plays", "{minutes} min")
        .replace("{minutes}", &pages.to_string())
}

/// Formats `value` with the translated thousands separator.
pub(super) fn grouped(value: u64) -> String {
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
    use stesura_core::page_kind::ChapterKind;

    fn page(kind: ChapterKind, number: Option<usize>) -> PageRole {
        PageRole {
            kind,
            number,
            is_alone: false,
        }
    }

    #[test]
    fn a_page_without_a_number_goes_by_its_name() {
        let left = |role| CornerText::new(role, 5, 0, SaveState::Saved).left;
        assert_eq!(left(page(ChapterKind::Prologue, None)), "Prologue · 5 %");
        assert_eq!(left(page(ChapterKind::Part, Some(2))), "Part II · 5 %");
    }

    fn text(state: SaveState) -> CornerText {
        let page = page(ChapterKind::Chapter, Some(3));
        CornerText::new(page, 42, 150_000, state)
    }

    #[test]
    fn saved_state_gives_both_corners() {
        let corner = text(SaveState::Saved);
        assert_eq!(corner.left, "Ch. 3 \u{b7} 42 %");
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
        let words =
            |n| CornerText::new(page(ChapterKind::Chapter, Some(1)), 0, n, SaveState::Saved).right;
        assert_eq!(words(0), "0 words \u{b7} Saved");
        assert_eq!(words(1), "1 word \u{b7} Saved");
        assert_eq!(words(2), "2 words \u{b7} Saved");
        assert_eq!(words(1_204), "1,204 words \u{b7} Saved");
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
    fn subtitle_joins_the_chapter_and_the_right_corner() {
        let corner = text(SaveState::Saved);
        assert_eq!(corner.subtitle(), "Ch. 3 \u{b7} 150,000 words \u{b7} Saved");
    }

    #[test]
    fn what_a_module_says_comes_first_and_the_total_leaves_when_there_is_no_room() {
        let corner = text(SaveState::Saved).led_by("1,240 today");
        assert_eq!(corner.right, "1,240 today · 150,000 words · Saved");
        assert_eq!(corner.right_short, "1,240 today · Saved");
        assert_eq!(corner.subtitle(), "Ch. 3 · 1,240 today · Saved");
        assert_eq!(corner.left, text(SaveState::Saved).left);
    }

    #[test]
    fn the_two_constants_have_their_bible_values() {
        assert_eq!(COMPACT_BREAKPOINT_SP, 600);
        assert_eq!(DESK_LABEL_MARGIN, 12);
    }

    #[test]
    fn full_form_needs_the_label_plus_both_desk_margins() {
        // Equality keeps the full form: the comparison is strict.
        assert_eq!(corner_form(224, 200), CornerForm::Full);
        assert_eq!(corner_form(223, 200), CornerForm::Short);
        assert_eq!(corner_form(0, 200), CornerForm::Short);
        assert_eq!(corner_form(-40, 200), CornerForm::Short);
        assert_eq!(corner_form(10_000, 200), CornerForm::Full);
        assert_eq!(corner_form(24, 0), CornerForm::Full);
        assert_eq!(corner_form(23, 0), CornerForm::Short);
    }

    #[test]
    fn corner_form_does_not_overflow_at_the_extremes() {
        assert_eq!(corner_form(0, i32::MAX), CornerForm::Short);
        assert_eq!(corner_form(i32::MAX - 1, i32::MAX), CornerForm::Short);
        assert_eq!(corner_form(0, i32::MIN), CornerForm::Full);
        assert_eq!(corner_form(i32::MIN, i32::MIN), CornerForm::Short);
    }

    #[test]
    fn the_short_form_is_the_save_state_alone() {
        use SaveState::*;
        for state in [Saved, Saving, NotSaved] {
            let corner = text(state);
            assert_eq!(corner.right_short, state.label());
            assert!(!corner.right_short.is_empty());
            assert!(!corner.right_short.chars().any(|c| c.is_ascii_digit()));
            assert_eq!(corner.left, text(Saved).left);
        }
        assert_ne!(text(Saved).right_short, text(NotSaved).right_short);
    }

    #[test]
    fn the_subtitle_uses_the_full_right_text() {
        let corner = text(SaveState::NotSaved);
        assert!(corner.subtitle().contains("150,000 words"));
        assert!(!corner.right.is_empty());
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

    /// The caret in scene 3 of 6, on page 4 of 8.
    const IN_A_SCENE: ScriptStatus = ScriptStatus {
        on_title: false,
        scene: Some(3),
        scenes: 6,
        page: Some(4),
        pages: 8,
    };

    #[test]
    fn a_screenplay_counts_scenes_pages_and_minutes() {
        let corner = CornerText::of_script(IN_A_SCENE, SaveState::Saved);
        assert_eq!(corner.left, "Scene 3 of 6");
        assert_eq!(corner.right, "Page 4 of 8 \u{b7} 8 min \u{b7} Saved");
        let bold: Vec<&str> = corner
            .strong_figures(&corner.right)
            .into_iter()
            .map(|range| &corner.right[range])
            .collect();
        assert_eq!(bold, ["4", "8"], "the minutes are not in bold");
        assert_eq!(corner.right_short, "Page 4 of 8 \u{b7} Saved");
    }

    #[test]
    fn the_title_page_of_a_screenplay_has_no_number() {
        let status = ScriptStatus {
            on_title: true,
            scene: None,
            ..IN_A_SCENE
        };
        let corner = CornerText::of_script(status, SaveState::Saved);
        assert_eq!(corner.left, "Title page");
        assert_eq!(corner.right, "8 pages \u{b7} 8 min \u{b7} Saved");
        let figures = corner.strong_figures(&corner.right);
        assert_eq!(figures.len(), 1);
        assert_eq!(figures[0], 0..1);
    }

    #[test]
    fn what_comes_before_the_pages_is_not_in_bold() {
        let corner = CornerText::of_script(IN_A_SCENE, SaveState::Saved).led_by("1,240 today");
        let bold = corner.strong_figures(&corner.right);
        assert_eq!(bold.len(), 2);
        assert_eq!(&corner.right[bold[0].clone()], "4");
    }
}
