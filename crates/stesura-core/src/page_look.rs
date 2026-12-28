//! How this computer shows the page and helps the typing (requirements UX-05, UX-06,
//! EDT-06, OPT-02 and OPT-04).
//!
//! These settings belong to the device and not to the library, so two computers that
//! share a library do not change each other's screen. What decides the look of the
//! printed book is in [`crate::page_style`].

/// The colours of the page. The chrome does not follow them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageProfile {
    Paper,
    Night,
    Light,
}

impl PageProfile {
    /// Every profile, in the order the author sees them.
    pub const ALL: [Self; 3] = [Self::Paper, Self::Night, Self::Light];

    /// The name of the profile in a settings file. It never changes.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Paper => "paper",
            Self::Night => "night",
            Self::Light => "light",
        }
    }

    /// The profile with this [`PageProfile::id`]; `None` for one this build does not
    /// have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|profile| profile.id() == id)
    }
}

/// The width of the sheet of the continuous page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageWidth {
    #[default]
    Regular,
    Wide,
    Wider,
}

impl PageWidth {
    /// Every width, in the order the author sees them.
    pub const ALL: [Self; 3] = [Self::Regular, Self::Wide, Self::Wider];

    /// The name of the width in a settings file. It never changes.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Wide => "wide",
            Self::Wider => "wider",
        }
    }

    /// The width with this [`PageWidth::id`]; `None` for one this build does not have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|width| width.id() == id)
    }
}

/// The size of the text on the page, in pixels at zoom 100 %.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSize(u8);

impl TextSize {
    /// The smallest and the largest (design bible 4.3).
    pub const MIN: u8 = 8;
    pub const MAX: u8 = 22;

    /// The size nearest to `pixels` that is allowed.
    #[must_use]
    pub fn new(pixels: u8) -> Self {
        Self(pixels.clamp(Self::MIN, Self::MAX))
    }

    /// Every size, from the smallest.
    pub fn all() -> impl Iterator<Item = Self> {
        (Self::MIN..=Self::MAX).map(Self)
    }

    #[must_use]
    pub fn pixels(self) -> u8 {
        self.0
    }
}

impl Default for TextSize {
    fn default() -> Self {
        Self(17)
    }
}

/// The size of the interface in per cent of the text size of the system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InterfaceSize(u8);

impl InterfaceSize {
    pub const ALL: [Self; 5] = [Self(90), Self(100), Self(110), Self(125), Self(150)];

    /// The size of `percent`; `None` for one that is not offered.
    #[must_use]
    pub fn from_percent(percent: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|size| size.0 == percent)
    }

    #[must_use]
    pub fn percent(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn factor(self) -> f64 {
        f64::from(self.0) / 100.0
    }
}

impl Default for InterfaceSize {
    fn default() -> Self {
        Self(100)
    }
}

/// The part of the text that Focus Mode leaves in full ink (EDT-08).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusUnit {
    #[default]
    Paragraph,
    Sentence,
}

impl FocusUnit {
    /// Every unit, in the order the author sees them.
    pub const ALL: [Self; 2] = [Self::Paragraph, Self::Sentence];

    /// The name of the unit in a settings file. It never changes.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Paragraph => "paragraph",
            Self::Sentence => "sentence",
        }
    }

    /// The unit with this [`FocusUnit::id`]; `None` for one this build does not have.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|unit| unit.id() == id)
    }
}

/// Every setting of the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageLook {
    /// `None` until the author chooses one: the page follows the system, Night with
    /// the dark style and Light with the light one.
    pub profile: Option<PageProfile>,
    pub text_size: TextSize,
    pub page_width: PageWidth,
    /// Brighter Interface for the page and the library.
    pub brighter_writing: bool,
    /// Brighter Interface for Outline, Notes and Darlings.
    pub brighter_panes: bool,
    /// `*word*` and `**word**` become italic and bold as they are typed.
    pub markdown_emphasis: bool,
    /// Quotation marks, apostrophes, dashes, ellipses and capitals are corrected as
    /// they are typed, in the language of the book.
    pub smart_typography: bool,
    /// The spaces, hyphens and soft hyphens that never break a line are marked.
    pub show_marks: bool,
    pub interface_size: InterfaceSize,
    /// Focus Mode dims the text around [`PageLook::focus_unit`]. This setting and
    /// the next two count only while the feature is on.
    pub focus_mode: bool,
    /// Kept while Focus Mode is off, so that turning it on goes back to it.
    pub focus_unit: FocusUnit,
    /// The line being written stays at the same height of the window.
    pub typewriter_scrolling: bool,
    /// The switch of the Vim keys: a habit of the author's hands at this computer, not
    /// a property of the library (OPT-04).
    pub vim_keys: bool,
}

/// The id of the one feature whose switch is a setting of the device.
const VIM_KEYS: &str = "vim-keys";

impl PageLook {
    /// Whether the feature `id` is on at this computer; `None` for a feature whose
    /// switch the library keeps.
    #[must_use]
    pub fn feature(&self, id: &str) -> Option<bool> {
        (id == VIM_KEYS).then_some(self.vim_keys)
    }

    /// Turns the feature `id` on or off at this computer. Nothing changes for a feature
    /// whose switch the library keeps, for which [`PageLook::feature`] has no answer.
    pub fn set_feature(&mut self, id: &str, enabled: bool) {
        if id == VIM_KEYS {
            self.vim_keys = enabled;
        }
    }
}

impl Default for PageLook {
    fn default() -> Self {
        Self {
            profile: None,
            text_size: TextSize::default(),
            page_width: PageWidth::default(),
            brighter_writing: false,
            brighter_panes: true,
            markdown_emphasis: true,
            smart_typography: true,
            show_marks: false,
            interface_size: InterfaceSize::default(),
            focus_mode: false,
            focus_unit: FocusUnit::default(),
            typewriter_scrolling: false,
            vim_keys: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FocusUnit, InterfaceSize, PageProfile, PageWidth, TextSize};

    #[test]
    fn every_choice_is_found_by_its_id() {
        for profile in PageProfile::ALL {
            assert_eq!(PageProfile::from_id(profile.id()), Some(profile));
        }
        for width in PageWidth::ALL {
            assert_eq!(PageWidth::from_id(width.id()), Some(width));
        }
        for unit in FocusUnit::ALL {
            assert_eq!(FocusUnit::from_id(unit.id()), Some(unit));
        }
        assert_eq!(FocusUnit::from_id("word"), None);
        assert_eq!(PageProfile::from_id("sepia"), None);
        assert_eq!(PageWidth::from_id("narrow"), None);
    }

    #[test]
    fn an_interface_size_is_one_of_those_offered() {
        for size in InterfaceSize::ALL {
            assert_eq!(InterfaceSize::from_percent(size.percent()), Some(size));
        }
        assert_eq!(InterfaceSize::from_percent(200), None);
        assert!((InterfaceSize::default().factor() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_text_size_stays_in_its_range() {
        assert_eq!(TextSize::new(3).pixels(), 8);
        assert_eq!(TextSize::new(90).pixels(), 22);
        assert_eq!(TextSize::default().pixels(), 17);
        assert_eq!(TextSize::all().count(), 15);
    }
}
