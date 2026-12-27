//! Composition layer between the feature registry and GTK: only the actions the
//! registry offers become `win.<name>` actions with accelerators.

#[cfg(feature = "fixture")]
use super::smoke::keyboard::{report, Line};
use adw::prelude::*;
use gtk::gio;
use stesura_core::features::{FeatureRegistry, FeatureStates, Platform};

/// The application handler of a registry action. A compiled-in action name with
/// no variant fails the test `every_offered_action_has_a_handler`.
#[derive(Clone, Copy)]
enum FeatureAction {
    #[cfg(feature = "fixture")]
    FixtureFirst,
    #[cfg(feature = "fixture")]
    FixtureSecond,
    /// The open book puts this action on the window itself, while a module offers
    /// what it needs. Only the accelerator is of this module.
    #[cfg(feature = "footnotes")]
    OfBook,
}

impl FeatureAction {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            #[cfg(feature = "fixture")]
            "fixture-first" => Some(Self::FixtureFirst),
            #[cfg(feature = "fixture")]
            "fixture-second" => Some(Self::FixtureSecond),
            #[cfg(feature = "footnotes")]
            "footnote" => Some(Self::OfBook),
            _ => None,
        }
    }

    /// Whether the action itself is put on the window here.
    fn is_registered_here(self) -> bool {
        match self {
            #[cfg(feature = "footnotes")]
            Self::OfBook => false,
            #[allow(unreachable_patterns, reason = "a build can have no other action")]
            _ => true,
        }
    }

    /// Runs the handler. The fixture actions have no effect outside the
    /// keyboard smoke.
    fn activate(self) {
        match self {
            #[cfg(feature = "fixture")]
            Self::FixtureFirst => report(Line::Action("fixture-first")),
            #[cfg(feature = "fixture")]
            Self::FixtureSecond => report(Line::Action("fixture-second")),
            #[cfg(feature = "footnotes")]
            Self::OfBook => {}
        }
    }
}

/// The names of the actions one call of [`register`] added to a window.
///
/// Keep the handle for as long as the actions may have to go: a caller that
/// changes the feature states calls [`FeatureActions::unregister`], then
/// `register` again with the new states.
#[derive(Debug, Default)]
pub(super) struct FeatureActions {
    names: Vec<&'static str>,
    /// Those of [`Self::names`] whose action this handle put on the window.
    own: Vec<&'static str>,
}

impl FeatureActions {
    /// Removes exactly the actions and accelerators this handle registered.
    ///
    /// It may be called any number of times: the first call removes, later ones
    /// find nothing and change nothing. Actions and accelerators of the shell
    /// are never touched, because only the names the handle holds are removed.
    pub(super) fn unregister(&self, window: &adw::ApplicationWindow, app: &adw::Application) {
        for name in &self.names {
            app.set_accels_for_action(&format!("win.{name}"), &[]);
        }
        for name in &self.own {
            window.remove_action(name);
        }
    }
}

/// Registers `win.<name>` with its accelerator for each action in
/// `registry.offered_actions(states, platform)` and nothing else, and returns
/// the handle that removes them again.
///
/// Call it when the window is built. A caller that later changes the states
/// calls `unregister` on the previous handle first, then this function again.
pub(super) fn register(
    window: &adw::ApplicationWindow,
    app: &adw::Application,
    registry: &FeatureRegistry,
    states: &FeatureStates,
    platform: Platform,
) -> FeatureActions {
    let (mut names, mut own) = (Vec::new(), Vec::new());
    // Each offered action gets one GAction; one without a handler is skipped,
    // which the tests rule out for every compiled-in descriptor.
    for offered in registry.offered_actions(states, platform) {
        let Some(handler) = FeatureAction::from_name(offered.name) else {
            continue;
        };
        if handler.is_registered_here() {
            let action = gio::SimpleAction::new(offered.name, None);
            action.connect_activate(move |_, _| handler.activate());
            window.add_action(&action);
            own.push(offered.name);
        }
        app.set_accels_for_action(&format!("win.{}", offered.name), &[offered.accelerator]);
        names.push(offered.name);
    }
    FeatureActions { names, own }
}

#[cfg(test)]
mod tests {
    use super::super::accelerators::SHORTCUTS;
    use super::FeatureAction;
    use stesura_core::features::{
        validate, ActionDescriptor, DefinitionFault, FeatureDescriptor, FeatureRegistry, Platform,
    };

    /// Every accelerator of the shell's shortcut table, which no feature action may reuse.
    fn shell_accelerators() -> Vec<&'static str> {
        SHORTCUTS
            .iter()
            .flat_map(|entry| entry.accelerators.iter().copied())
            .collect()
    }

    /// Iterates the descriptors, not the offered actions, so that an action of
    /// any platform or state is covered. Vacuous without optional features.
    #[test]
    fn every_offered_action_has_a_handler() {
        let descriptors = FeatureRegistry::compiled().descriptors();

        for action in descriptors.iter().flat_map(|feature| feature.actions) {
            assert!(
                FeatureAction::from_name(action.name).is_some(),
                "{}",
                action.name
            );
        }
        assert_eq!(validate(descriptors, &shell_accelerators()), Ok(()));
    }

    #[test]
    fn only_compiled_action_names_have_a_handler() {
        for name in ["fixture-first", "fixture-second"] {
            assert_eq!(
                FeatureAction::from_name(name).is_some(),
                cfg!(feature = "fixture"),
                "{name}"
            );
        }
        for name in ["", "win.fixture-first", "unknown"] {
            assert!(FeatureAction::from_name(name).is_none(), "{name:?}");
        }
    }

    #[test]
    fn a_feature_cannot_take_a_shell_accelerator() {
        const CLASHING: &[FeatureDescriptor] = &[FeatureDescriptor {
            id: "clashing",
            label: "Label",
            description: "Description",
            platforms: &[Platform::GnomeDesktop],
            actions: &[ActionDescriptor {
                name: "back",
                label: "Action",
                accelerator: "<Alt>Left",
            }],
        }];

        assert!(shell_accelerators().contains(&"<Alt>Left"));
        assert_eq!(
            validate(CLASHING, &shell_accelerators()),
            Err(DefinitionFault::DuplicateAccelerator("back"))
        );
    }
}
