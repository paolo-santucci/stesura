//! Registry of the optional features compiled into this build.
//!
//! The module does no I/O and no translation: every text is a msgid that the
//! application translates. Feature modules never import each other.

use crate::{Error, Result};
use std::collections::{BTreeMap, HashSet};

#[cfg(feature = "alignment-fonts")]
mod alignment_fonts;
#[cfg(feature = "cards")]
mod cards;
#[cfg(feature = "chapter-notes")]
mod chapter_notes;
#[cfg(feature = "covers")]
mod covers;
#[cfg(feature = "fixture")]
mod fixture;
#[cfg(feature = "focus-mode")]
mod focus_mode;
#[cfg(feature = "footnotes")]
mod footnotes;
#[cfg(feature = "goals")]
mod goals;
#[cfg(feature = "litrpg")]
mod litrpg;
#[cfg(feature = "more-exports")]
mod more_exports;
#[cfg(feature = "page-views")]
mod page_views;
#[cfg(feature = "pen-names")]
mod pen_names;
#[cfg(feature = "poetry")]
mod poetry;
#[cfg(feature = "read-aloud")]
mod read_aloud;
#[cfg(feature = "screenplay")]
mod screenplay;
#[cfg(feature = "vim-keys")]
mod vim_keys;

const COMPILED: &[FeatureDescriptor] = &[
    #[cfg(feature = "cards")]
    cards::DESCRIPTOR,
    #[cfg(feature = "chapter-notes")]
    chapter_notes::DESCRIPTOR,
    #[cfg(feature = "footnotes")]
    footnotes::DESCRIPTOR,
    #[cfg(feature = "poetry")]
    poetry::DESCRIPTOR,
    #[cfg(feature = "alignment-fonts")]
    alignment_fonts::DESCRIPTOR,
    #[cfg(feature = "goals")]
    goals::DESCRIPTOR,
    #[cfg(feature = "page-views")]
    page_views::DESCRIPTOR,
    #[cfg(feature = "focus-mode")]
    focus_mode::DESCRIPTOR,
    #[cfg(feature = "more-exports")]
    more_exports::DESCRIPTOR,
    #[cfg(feature = "covers")]
    covers::DESCRIPTOR,
    #[cfg(feature = "screenplay")]
    screenplay::DESCRIPTOR,
    #[cfg(feature = "litrpg")]
    litrpg::DESCRIPTOR,
    #[cfg(feature = "read-aloud")]
    read_aloud::DESCRIPTOR,
    #[cfg(feature = "pen-names")]
    pen_names::DESCRIPTOR,
    #[cfg(feature = "vim-keys")]
    vim_keys::DESCRIPTOR,
    #[cfg(feature = "fixture")]
    fixture::DESCRIPTOR,
];

/// Marks a msgid for the template of the catalogs (`po/update-pot.sh`). The core
/// does not translate; the Features page looks the msgid up.
#[cfg(any(
    feature = "alignment-fonts",
    feature = "chapter-notes",
    feature = "covers",
    feature = "focus-mode",
    feature = "footnotes",
    feature = "goals",
    feature = "more-exports",
    feature = "litrpg",
    feature = "page-views",
    feature = "pen-names",
    feature = "poetry",
    feature = "read-aloud",
    feature = "screenplay",
    feature = "vim-keys"
))]
const fn translatable(msgid: &'static str) -> &'static str {
    msgid
}

/// The features every book had before they got a switch (OPT-01). A library that
/// was there before the switch keeps them on; a new one starts without them. The list
/// is closed: a feature that is new to the author is off everywhere.
pub(crate) const ONCE_ALWAYS_ON: &[&str] = &["chapter-notes", "poetry"];

const MAX_NAME_BYTES: usize = 64;

/// A platform an optional feature can run on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// The GNOME desktop application.
    GnomeDesktop,
    /// The Android application.
    Android,
}

/// One action of an optional feature.
#[derive(Debug, PartialEq, Eq)]
pub struct ActionDescriptor {
    /// GAction name without the `win.` prefix: `[a-z][a-z0-9-]*`, at most 64
    /// bytes, unique across every compiled-in feature and the shell actions.
    pub name: &'static str,
    /// msgid of the action label.
    pub label: &'static str,
    /// The keyboard path, in GTK accelerator syntax. Never empty.
    pub accelerator: &'static str,
}

/// One optional feature, off until the author enables it.
#[derive(Debug, PartialEq, Eq)]
pub struct FeatureDescriptor {
    /// Stable stored ID: `[a-z][a-z0-9-]*`, at most 64 bytes. Never renamed
    /// once released.
    pub id: &'static str,
    /// msgid of the feature name.
    pub label: &'static str,
    /// msgid of the one-line description.
    pub description: &'static str,
    /// Where the feature runs: non-empty, without duplicates.
    pub platforms: &'static [Platform],
    /// May be empty for a feature that only shows content.
    pub actions: &'static [ActionDescriptor],
}

/// The features compiled into this build, fixed for the life of the process.
#[derive(Clone, Copy, Debug)]
pub struct FeatureRegistry {
    descriptors: &'static [FeatureDescriptor],
}

impl FeatureRegistry {
    /// Every descriptor whose Cargo feature is enabled in this build, in a
    /// fixed order.
    pub fn compiled() -> Self {
        Self {
            descriptors: COMPILED,
        }
    }

    /// All descriptors, enabled or not.
    pub fn descriptors(&self) -> &'static [FeatureDescriptor] {
        self.descriptors
    }

    /// The descriptor with exactly this ID, if it is compiled in.
    pub fn get(&self, id: &str) -> Option<&'static FeatureDescriptor> {
        self.descriptors.iter().find(|feature| feature.id == id)
    }

    /// True when the feature is compiled in and enabled in `states`.
    pub fn is_enabled(&self, states: &FeatureStates, id: &str) -> bool {
        self.get(id).is_some() && states.enabled(id)
    }

    /// Actions of the features that are compiled in, enabled and available on
    /// `platform`, in descriptor order. The only source the UI may register.
    pub fn offered_actions(
        &self,
        states: &FeatureStates,
        platform: Platform,
    ) -> Vec<&'static ActionDescriptor> {
        self.descriptors
            .iter()
            .filter(|feature| states.enabled(feature.id) && feature.platforms.contains(&platform))
            .flat_map(|feature| feature.actions)
            .collect()
    }
}

/// Enabled flags by feature ID. It may hold IDs this build does not register,
/// so that saving can write them back unchanged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeatureStates {
    values: BTreeMap<String, bool>,
}

impl FeatureStates {
    /// States exactly as stored, unknown IDs included. Only the storage layer
    /// builds them this way; other callers go through [`FeatureStates::set`].
    pub(crate) fn from_stored(values: BTreeMap<String, bool>) -> Self {
        Self { values }
    }

    /// Every stored flag, ordered by ID, for the storage layer to write back.
    pub(crate) fn stored(&self) -> &BTreeMap<String, bool> {
        &self.values
    }

    /// The stored flag; false when the ID is absent.
    pub fn enabled(&self, id: &str) -> bool {
        self.values.get(id).copied().unwrap_or(false)
    }

    /// Whether a flag is stored for `id`, on or off.
    pub(crate) fn has(&self, id: &str) -> bool {
        self.values.contains_key(id)
    }

    /// Stores the flag of a compiled-in feature.
    ///
    /// # Errors
    /// [`Error::UnknownFeature`] when `registry` does not hold `id`. Nothing
    /// changes.
    pub fn set(&mut self, registry: &FeatureRegistry, id: &str, enabled: bool) -> Result<()> {
        let feature = registry.get(id).ok_or(Error::UnknownFeature)?;
        self.values.insert(feature.id.to_owned(), enabled);
        Ok(())
    }
}

/// A programmer fault in the compiled-in descriptors, found by a test and never
/// by an author. Each variant names the offending feature ID or action.
#[derive(Debug, PartialEq, Eq)]
pub enum DefinitionFault {
    /// A feature ID breaks the ID syntax.
    InvalidId(&'static str),
    /// Two features share an ID.
    DuplicateId(&'static str),
    /// A feature names no platform.
    NoPlatform(&'static str),
    /// An action name breaks the name syntax.
    InvalidActionName(&'static str),
    /// Two actions share a name.
    DuplicateAction(&'static str),
    /// An action has no keyboard path.
    MissingAccelerator(&'static str),
    /// An action reuses an accelerator of another action or of the shell.
    DuplicateAccelerator(&'static str),
    /// A label or description msgid is empty.
    EmptyText(&'static str),
}

/// Checks ID syntax and uniqueness, platforms, action names, non-empty msgids
/// and accelerators, and accelerator uniqueness against `reserved`, the
/// accelerators of the shell. Accelerators are compared as written.
///
/// # Errors
/// The first [`DefinitionFault`] in descriptor order.
pub fn validate(
    descriptors: &[FeatureDescriptor],
    reserved: &[&str],
) -> std::result::Result<(), DefinitionFault> {
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    let mut accelerators: HashSet<&str> = reserved.iter().copied().collect();
    for feature in descriptors {
        validate_feature(feature)?;
        if !ids.insert(feature.id) {
            return Err(DefinitionFault::DuplicateId(feature.id));
        }
        for action in feature.actions {
            validate_action(action)?;
            if !names.insert(action.name) {
                return Err(DefinitionFault::DuplicateAction(action.name));
            }
            if !accelerators.insert(action.accelerator) {
                return Err(DefinitionFault::DuplicateAccelerator(action.name));
            }
        }
    }
    Ok(())
}

/// Rules a feature must meet on its own.
fn validate_feature(feature: &FeatureDescriptor) -> std::result::Result<(), DefinitionFault> {
    if !is_name(feature.id) {
        return Err(DefinitionFault::InvalidId(feature.id));
    }
    if feature.label.is_empty() || feature.description.is_empty() {
        return Err(DefinitionFault::EmptyText(feature.id));
    }
    if feature.platforms.is_empty() {
        return Err(DefinitionFault::NoPlatform(feature.id));
    }
    Ok(())
}

/// Rules an action must meet on its own.
fn validate_action(action: &ActionDescriptor) -> std::result::Result<(), DefinitionFault> {
    if !is_name(action.name) {
        return Err(DefinitionFault::InvalidActionName(action.name));
    }
    if action.label.is_empty() {
        return Err(DefinitionFault::EmptyText(action.name));
    }
    if action.accelerator.is_empty() {
        return Err(DefinitionFault::MissingAccelerator(action.name));
    }
    Ok(())
}

/// The syntax shared by feature IDs and action names.
fn is_name(name: &str) -> bool {
    name.len() <= MAX_NAME_BYTES
        && name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::{
        validate, ActionDescriptor, DefinitionFault, FeatureDescriptor, FeatureRegistry,
        FeatureStates, Platform,
    };
    use crate::Error;
    use std::collections::BTreeMap;

    const RESERVED: &[&str] = &["<Alt>Left"];

    const fn action(name: &'static str, accelerator: &'static str) -> ActionDescriptor {
        ActionDescriptor {
            name,
            label: "Action",
            accelerator,
        }
    }

    const fn feature(id: &'static str, actions: &'static [ActionDescriptor]) -> FeatureDescriptor {
        FeatureDescriptor {
            id,
            label: "Label",
            description: "Description",
            platforms: &[Platform::GnomeDesktop],
            actions,
        }
    }

    /// States as a later load could hold them, including IDs this build omits.
    fn stored(id: &str) -> FeatureStates {
        FeatureStates {
            values: BTreeMap::from([(id.to_owned(), true)]),
        }
    }

    fn offered(
        registry: FeatureRegistry,
        states: &FeatureStates,
        platform: Platform,
    ) -> Vec<&'static str> {
        registry
            .offered_actions(states, platform)
            .iter()
            .map(|action| action.name)
            .collect()
    }

    #[cfg(not(any(
        feature = "alignment-fonts",
        feature = "cards",
        feature = "chapter-notes",
        feature = "covers",
        feature = "fixture",
        feature = "footnotes",
        feature = "focus-mode",
        feature = "goals",
        feature = "more-exports",
        feature = "litrpg",
        feature = "page-views",
        feature = "pen-names",
        feature = "poetry",
        feature = "read-aloud",
        feature = "screenplay",
        feature = "vim-keys"
    )))]
    #[test]
    fn a_build_without_optional_features_registers_nothing() {
        let registry = FeatureRegistry::compiled();

        assert!(registry.descriptors().is_empty());
        assert!(!registry.is_enabled(&stored("fixture"), "fixture"));
        assert_eq!(
            offered(registry, &stored("fixture"), Platform::GnomeDesktop),
            [""; 0]
        );
    }

    #[test]
    fn each_build_registers_its_own_features_only() {
        let descriptors = FeatureRegistry::compiled().descriptors();
        let ids: Vec<_> = descriptors.iter().map(|feature| feature.id).collect();
        let built = [
            ("cards", cfg!(feature = "cards")),
            ("chapter-notes", cfg!(feature = "chapter-notes")),
            ("footnotes", cfg!(feature = "footnotes")),
            ("poetry", cfg!(feature = "poetry")),
            ("alignment-fonts", cfg!(feature = "alignment-fonts")),
            ("goals", cfg!(feature = "goals")),
            ("page-views", cfg!(feature = "page-views")),
            ("focus-mode", cfg!(feature = "focus-mode")),
            ("more-exports", cfg!(feature = "more-exports")),
            ("covers", cfg!(feature = "covers")),
            ("screenplay", cfg!(feature = "screenplay")),
            ("litrpg", cfg!(feature = "litrpg")),
            ("read-aloud", cfg!(feature = "read-aloud")),
            ("pen-names", cfg!(feature = "pen-names")),
            ("vim-keys", cfg!(feature = "vim-keys")),
            ("fixture", cfg!(feature = "fixture")),
        ];
        let expected: Vec<_> = built.iter().filter(|(_, is)| *is).map(|b| b.0).collect();

        assert_eq!(ids, expected);
        assert_eq!(validate(descriptors, RESERVED), Ok(()));
    }

    #[cfg(feature = "cards")]
    #[test]
    fn the_corkboard_is_off_until_enabled_and_adds_no_window_action() {
        let registry = FeatureRegistry::compiled();
        let mut states = FeatureStates::default();
        assert!(!registry.is_enabled(&states, "cards"));

        states.set(&registry, "cards", true).unwrap();

        assert!(registry.is_enabled(&states, "cards"));
        assert_eq!(offered(registry, &states, Platform::GnomeDesktop), [""; 0]);
    }

    #[cfg(feature = "footnotes")]
    #[test]
    fn footnotes_offer_their_command_only_when_enabled() {
        let registry = FeatureRegistry::compiled();
        let mut states = FeatureStates::default();
        assert_eq!(offered(registry, &states, Platform::GnomeDesktop), [""; 0]);

        states.set(&registry, "footnotes", true).unwrap();

        let offered = offered(registry, &states, Platform::GnomeDesktop);
        assert_eq!(offered, ["footnote"]);
    }

    #[cfg(feature = "fixture")]
    #[test]
    fn the_fixture_has_two_actions_on_both_platforms() {
        let fixture = FeatureRegistry::compiled().get("fixture").unwrap();

        assert_eq!(fixture.actions.len(), 2);
        assert_eq!(
            fixture.platforms,
            [Platform::GnomeDesktop, Platform::Android]
        );
    }

    #[cfg(feature = "page-views")]
    #[test]
    fn page_views_are_for_the_desktop_and_take_no_action_name() {
        let descriptors = FeatureRegistry::compiled().descriptors();
        let found = descriptors.iter().find(|found| found.id == "page-views");
        let page_views = found.expect("the module is registered");

        assert!(page_views.actions.is_empty());
        assert_eq!(page_views.platforms, [Platform::GnomeDesktop]);
        assert_eq!(validate(descriptors, RESERVED), Ok(()));
    }

    #[cfg(feature = "fixture")]
    #[test]
    fn fixture_actions_are_offered_only_when_enabled() {
        let registry = FeatureRegistry::compiled();
        let mut states = FeatureStates::default();
        assert_eq!(offered(registry, &states, Platform::GnomeDesktop), [""; 0]);

        states.set(&registry, "fixture", true).unwrap();

        assert!(states.enabled("fixture"));
        assert!(registry.is_enabled(&states, "fixture"));
        assert_eq!(
            offered(registry, &states, Platform::GnomeDesktop),
            ["fixture-first", "fixture-second"]
        );
        states.set(&registry, "fixture", false).unwrap();
        assert!(!registry.is_enabled(&states, "fixture"));
    }

    #[test]
    fn only_exact_ids_are_found() {
        let registry = FeatureRegistry::compiled();

        for id in ["not-a-feature", "", "Fixture"] {
            assert!(registry.get(id).is_none(), "{id:?}");
        }
        assert_eq!(registry.get("fixture").is_some(), cfg!(feature = "fixture"));
    }

    #[test]
    fn an_unknown_feature_cannot_be_set_and_states_stay() {
        let mut states = stored("kept");

        let result = states.set(&FeatureRegistry::compiled(), "future-thing", true);

        assert!(matches!(result, Err(Error::UnknownFeature)));
        assert_eq!(states, stored("kept"));
        assert!(!FeatureStates::default().enabled("fixture"));
    }

    #[test]
    fn a_platform_the_feature_does_not_name_is_offered_nothing() {
        const ANDROID_ONLY: &[FeatureDescriptor] = &[FeatureDescriptor {
            platforms: &[Platform::Android],
            ..feature("mobile", &[action("go", "<Primary>g")])
        }];
        let registry = FeatureRegistry {
            descriptors: ANDROID_ONLY,
        };

        assert_eq!(
            offered(registry, &stored("mobile"), Platform::GnomeDesktop),
            [""; 0]
        );
        assert_eq!(
            offered(registry, &stored("mobile"), Platform::Android),
            ["go"]
        );
    }

    fn fault(descriptors: &[FeatureDescriptor]) -> Option<DefinitionFault> {
        validate(descriptors, RESERVED).err()
    }

    #[test]
    fn ids_are_short_lowercase_names() {
        const SIXTY_FOUR: &str = "abcdefghijklmnopabcdefghijklmnopabcdefghijklmnopabcdefghijklmnop";
        const SIXTY_FIVE: &str =
            "abcdefghijklmnopabcdefghijklmnopabcdefghijklmnopabcdefghijklmnopq";
        assert_eq!((SIXTY_FOUR.len(), SIXTY_FIVE.len()), (64, 65));

        for id in ["Bad", "1x", "", "a_b", SIXTY_FIVE] {
            assert_eq!(
                fault(&[feature(id, &[])]),
                Some(DefinitionFault::InvalidId(id))
            );
        }
        assert_eq!(fault(&[feature(SIXTY_FOUR, &[])]), None);
        assert_eq!(fault(&[feature("a-1", &[])]), None);
    }

    #[test]
    fn feature_definition_faults_name_the_feature() {
        assert_eq!(
            fault(&[feature("a", &[]), feature("a", &[])]),
            Some(DefinitionFault::DuplicateId("a"))
        );
        let nowhere = FeatureDescriptor {
            platforms: &[],
            ..feature("a", &[])
        };
        assert_eq!(fault(&[nowhere]), Some(DefinitionFault::NoPlatform("a")));
        let unnamed = FeatureDescriptor {
            label: "",
            ..feature("a", &[])
        };
        let undescribed = FeatureDescriptor {
            description: "",
            ..feature("a", &[])
        };
        for descriptor in [unnamed, undescribed] {
            assert_eq!(fault(&[descriptor]), Some(DefinitionFault::EmptyText("a")));
        }
    }

    #[test]
    fn action_definition_faults_name_the_action() {
        const BAD_NAME: &[ActionDescriptor] = &[action("win.go", "<Primary>g")];
        const FIRST: &[ActionDescriptor] = &[action("go", "<Primary>g")];
        const SAME_NAME: &[ActionDescriptor] = &[action("go", "<Primary>h")];
        const NO_KEY: &[ActionDescriptor] = &[action("go", "")];
        const SAME_KEY: &[ActionDescriptor] = &[action("stop", "<Primary>g")];
        const SHELL_KEY: &[ActionDescriptor] = &[action("back", "<Alt>Left")];
        const NO_LABEL: &[ActionDescriptor] = &[ActionDescriptor {
            label: "",
            ..action("go", "<Primary>g")
        }];

        let cases = [
            (BAD_NAME, DefinitionFault::InvalidActionName("win.go")),
            (NO_KEY, DefinitionFault::MissingAccelerator("go")),
            (SHELL_KEY, DefinitionFault::DuplicateAccelerator("back")),
            (NO_LABEL, DefinitionFault::EmptyText("go")),
        ];
        for (actions, expected) in cases {
            assert_eq!(fault(&[feature("a", actions)]), Some(expected));
        }
        assert_eq!(
            fault(&[feature("a", FIRST), feature("b", SAME_NAME)]),
            Some(DefinitionFault::DuplicateAction("go"))
        );
        assert_eq!(
            fault(&[feature("a", FIRST), feature("b", SAME_KEY)]),
            Some(DefinitionFault::DuplicateAccelerator("stop"))
        );
    }
}
