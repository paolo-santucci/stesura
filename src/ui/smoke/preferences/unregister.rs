//! Smoke scenario of the feature-action handle: `register` adds the `win.<name>`
//! actions and accelerators of the offered features, and `unregister` removes
//! exactly those, as often as it is called.
//!
//! The scenario needs a registered feature, which only the `fixture` build has.
//! The module is compiled under that feature; a build without optional features
//! has no descriptor, so there is nothing to register and the scenario would be
//! vacuous there.
//!
//! A failed assertion panics, so `--smoke` fails. Run with
//! `G_DEBUG=fatal-criticals` so that a GLib critical, such as a duplicate
//! registration, aborts instead of scrolling by.

use crate::ui::feature_actions;
use adw::prelude::*;
use gtk::gio;
use stesura_core::features::{FeatureRegistry, FeatureStates, Platform};

/// The names and accelerators of the fixture descriptor, in registry order.
fn expected(registry: &FeatureRegistry) -> Vec<(&'static str, &'static str)> {
    registry
        .descriptors()
        .iter()
        .flat_map(|feature| feature.actions)
        .map(|action| (action.name, action.accelerator))
        .collect()
}

/// The accelerators as GTK stores them, so that `<Primary>` and `<Control>` compare
/// equal: GTK returns the normalised spelling, not the one it was given.
fn normalised<S: AsRef<str>>(
    accelerators: &[S],
) -> Vec<Option<(gtk::gdk::Key, gtk::gdk::ModifierType)>> {
    accelerators
        .iter()
        .map(|accelerator| gtk::accelerator_parse(accelerator.as_ref()))
        .collect()
}

/// How many actions of `window` carry `name`.
fn occurrences(window: &adw::ApplicationWindow, name: &str) -> usize {
    window
        .list_actions()
        .iter()
        .filter(|listed| listed.as_str() == name)
        .count()
}

pub(super) fn run() {
    let app = gio::Application::default()
        .and_downcast::<adw::Application>()
        .expect("the smoke application is the default one");
    let window = adw::ApplicationWindow::new(&app);
    let registry = FeatureRegistry::compiled();
    let mut states = FeatureStates::default();
    states
        .set(&registry, "fixture", true)
        .expect("the fixture feature is registered");
    let wanted = expected(&registry);
    assert_eq!(wanted.len(), 2, "the fixture descriptor has two actions");

    let handle =
        feature_actions::register(&window, &app, &registry, &states, Platform::GnomeDesktop);
    for (name, accelerator) in &wanted {
        assert!(window.lookup_action(name).is_some(), "{name} is registered");
        assert_eq!(
            normalised(&app.accels_for_action(&format!("win.{name}"))),
            normalised(&[*accelerator]),
            "{name} has its accelerator"
        );
    }

    handle.unregister(&window, &app);
    for (name, _) in &wanted {
        assert!(window.lookup_action(name).is_none(), "{name} is removed");
        assert!(
            app.accels_for_action(&format!("win.{name}")).is_empty(),
            "{name} has no accelerator left"
        );
    }

    // A second call has nothing left to remove and must change nothing.
    handle.unregister(&window, &app);
    for (name, _) in &wanted {
        assert!(window.lookup_action(name).is_none(), "{name} stays removed");
    }

    // Registering again adds each name exactly once.
    let handle =
        feature_actions::register(&window, &app, &registry, &states, Platform::GnomeDesktop);
    for (name, accelerator) in &wanted {
        assert_eq!(occurrences(&window, name), 1, "{name} is registered once");
        assert_eq!(
            normalised(&app.accels_for_action(&format!("win.{name}"))),
            normalised(&[*accelerator])
        );
    }

    handle.unregister(&window, &app);
    window.destroy();
}
