//! The feature states of the open library, and what follows when one changes.
//!
//! `FeatureState` owns the registry, the `LibraryState` read from
//! `library.toml` and the handle of the registered feature actions. Changing a
//! flag is explicit and ordered, with no observer list: the new state is saved
//! first, and only after the save succeeded does it replace the stored state,
//! re-register the actions and update the hosts of the open book (HD-09).
//!
//! A feature that is a habit of the author at this computer, such as the Vim keys, has
//! its flag among the settings of the device instead (OPT-04).
//!
//! No `RefCell` borrow of this type is held while GTK runs: adding or removing
//! an action emits signals that other code answers, so each borrow ends in the
//! statement that takes it.

#![allow(
    dead_code,
    reason = "the window, the Features page and the fixture module consume this in the following tasks of Milestone 6A"
)]

use std::cell::RefCell;
use std::rc::Rc;

use gtk::glib;
use stesura_core::features::{FeatureRegistry, Platform};
use stesura_core::storage::{Library, LibraryState};
use stesura_core::Error;

use super::feature_actions::{self, FeatureActions};
use super::feature_modules::{ModuleUi, MODULES};
use super::hosts::{BookHosts, HostError, Owner};
use super::look;
use super::look_store::LookStore;

/// What a toggle needs from the window that asks for it.
pub(super) struct ToggleContext<'a> {
    /// The library whose `library.toml` holds the flags.
    pub(super) library: &'a Library,
    /// The window whose actions follow the flags.
    pub(super) window: &'a adw::ApplicationWindow,
    /// The application that holds the accelerators of those actions.
    pub(super) app: &'a adw::Application,
    /// The hosts of the open book; `None` while no book is open.
    pub(super) hosts: Option<&'a BookHosts>,
}

/// The feature flags of one library and the actions registered for them.
pub(super) struct FeatureState {
    registry: FeatureRegistry,
    platform: Platform,
    modules: &'static [ModuleUi],
    /// The flags as stored; defaults when `library.toml` could not be read.
    stored: RefCell<LibraryState>,
    /// Where the flags of this computer are kept.
    looks: LookStore,
    actions: RefCell<FeatureActions>,
}

impl FeatureState {
    /// Reads `library.toml` and registers the actions of the enabled features.
    ///
    /// A read error keeps the default state, so that the books still open, and
    /// is returned for the caller to report. Nothing is written then, so a damaged
    /// file is never replaced.
    ///
    /// The features that every book once had get their flag here, the first time this
    /// build opens the library (OPT-01). The flag is stored at once: later a new library
    /// would look like one from before. A flag that cannot be stored counts for as long
    /// as the window is open, and is logged.
    pub(super) fn new(
        library: &Library,
        looks: &LookStore,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
    ) -> (Rc<Self>, Option<Error>) {
        Self::new_with_modules(library, looks, window, app, MODULES)
    }

    /// As [`FeatureState::new`], with the list of modules given instead of the
    /// compiled one, so that a smoke can offer a module that is not compiled in.
    pub(super) fn new_with_modules(
        library: &Library,
        looks: &LookStore,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
        modules: &'static [ModuleUi],
    ) -> (Rc<Self>, Option<Error>) {
        let registry = FeatureRegistry::compiled();
        let read = library.library_state().and_then(|mut stored| {
            let is_changed = library.settle_features(&mut stored, &registry)?;
            Ok((stored, is_changed))
        });
        let (stored, error) = match read {
            Ok((mut stored, is_changed)) => {
                if is_changed {
                    if let Err(error) = library.save_library_state(&mut stored) {
                        glib::g_warning!(
                            "stesura",
                            "the switches of this library could not be stored: {error:?}"
                        );
                    }
                }
                (stored, None)
            }
            Err(error) => (LibraryState::default(), Some(error)),
        };
        let platform = Platform::GnomeDesktop;
        let actions =
            feature_actions::register(window, app, &registry, stored.features(), platform);
        let state = Rc::new(Self {
            registry,
            platform,
            modules,
            stored: RefCell::new(stored),
            looks: looks.clone(),
            actions: RefCell::new(actions),
        });
        (state, error)
    }

    /// The features compiled into this build.
    pub(super) fn registry(&self) -> &FeatureRegistry {
        &self.registry
    }

    /// True when the feature is compiled in and enabled in the stored state.
    pub(super) fn enabled(&self, id: &str) -> bool {
        if let Some(is_on) = look::current().device.feature(id) {
            return is_on && self.registry.get(id).is_some();
        }
        self.registry
            .is_enabled(self.stored.borrow().features(), id)
    }

    /// Saves the flag of `id`; only after the save succeeded does it replace
    /// the stored state, register the actions again and update the hosts of the
    /// open book.
    ///
    /// A module whose items cannot be installed is logged and removed again;
    /// the flag stays saved, because the file is the owner's decision.
    ///
    /// # Errors
    ///
    /// The core's `UnknownFeature`, `ExternalChange`, `InvalidRegistry`,
    /// `Serialization` or `Io`. The stored state, the actions and the hosts
    /// are then unchanged, except after `ExternalChange`: the file was changed by
    /// another writer, so the state is read again and adopted (EC-12).
    pub(super) fn set(
        &self,
        id: &str,
        enabled: bool,
        context: &ToggleContext<'_>,
    ) -> Result<(), Error> {
        if look::current().device.feature(id).is_some() {
            self.looks
                .change_device(|look| look.set_feature(id, enabled))?;
            self.follow(context.hosts, |module, _| module.feature_id == id);
            return Ok(());
        }
        let mut next = self.stored.borrow().clone();
        next.features_mut().set(&self.registry, id, enabled)?;
        if let Err(error) = context.library.save_library_state(&mut next) {
            // Another process wrote the file first (EC-12): the switches, the
            // actions and the hosts follow what is on disk, which is never overwritten.
            if matches!(error, Error::ExternalChange) {
                self.refresh_from_disk(context);
            }
            return Err(error);
        }
        self.adopt(next, context, Some(id));
        Ok(())
    }

    /// Re-reads `library.toml` after an `ExternalChange` and adopts it. A read
    /// that fails too leaves the stored state as it was, and is logged.
    fn refresh_from_disk(&self, context: &ToggleContext<'_>) {
        let read = context.library.library_state().and_then(|mut fresh| {
            // Stored with the next switch the author uses.
            context
                .library
                .settle_features(&mut fresh, &self.registry)?;
            Ok(fresh)
        });
        match read {
            Ok(fresh) => self.adopt(fresh, context, None),
            Err(error) => glib::g_warning!(
                "stesura",
                "library.toml could not be read again after an outside change: {error:?}"
            ),
        }
    }

    /// Makes `next` the stored state, registers the actions again and updates the
    /// hosts of the open book. `only` names the one feature whose module is
    /// installed again (a saved toggle); `None` reinstalls the modules whose flag
    /// differs from the state replaced (a refresh from disk).
    fn adopt(&self, next: LibraryState, context: &ToggleContext<'_>, only: Option<&str>) {
        let was: Vec<bool> = self
            .modules
            .iter()
            .map(|module| self.enabled(module.feature_id))
            .collect();
        let features = next.features().clone();
        *self.stored.borrow_mut() = next;
        // The previous handle leaves the cell before any action changes.
        let previous = self.actions.take();
        previous.unregister(context.window, context.app);
        let registered = feature_actions::register(
            context.window,
            context.app,
            &self.registry,
            &features,
            self.platform,
        );
        *self.actions.borrow_mut() = registered;

        self.follow(context.hosts, |module, index| match only {
            Some(id) => module.feature_id == id,
            None => was[index] != self.enabled(module.feature_id),
        });
    }

    /// Takes the modules that `is_touched` names, with their place in the list, out of
    /// the hosts of the open book, and installs again those that are on.
    ///
    /// A module whose items cannot be installed is logged and removed again.
    fn follow(&self, hosts: Option<&BookHosts>, is_touched: impl Fn(&ModuleUi, usize) -> bool) {
        let Some(hosts) = hosts else {
            return;
        };
        for (index, module) in self.modules.iter().enumerate() {
            if !is_touched(module, index) {
                continue;
            }
            // Items leave by owner first, so an enabled module never doubles.
            hosts.remove_owner(Owner::Feature(module.feature_id));
            if self.enabled(module.feature_id) {
                // The fault is logged by the call; the flag stays saved.
                let _ = Self::install(module, hosts);
            }
        }
    }

    /// Installs the contributions of every enabled compiled module.
    ///
    /// A module that fails is removed again, a warning is logged, and the next
    /// module still installs, so one faulty module cannot stop a book from
    /// opening.
    ///
    /// # Errors
    ///
    /// The first `HostError`, returned after every module was tried.
    pub(super) fn contribute(&self, hosts: &BookHosts) -> Result<(), HostError> {
        let mut first_fault = None;
        // Each enabled module installs on its own; a fault is kept, not raised.
        for module in self.modules {
            if !self.enabled(module.feature_id) {
                continue;
            }
            if let Err(fault) = Self::install(module, hosts) {
                first_fault.get_or_insert(fault);
            }
        }
        match first_fault {
            Some(fault) => Err(fault),
            None => Ok(()),
        }
    }

    /// Runs one module's `install`. On a fault everything that module's owner
    /// added is removed again and a warning is logged.
    fn install(module: &ModuleUi, hosts: &BookHosts) -> Result<(), HostError> {
        let Err(fault) = (module.install)(hosts) else {
            return Ok(());
        };
        hosts.remove_owner(Owner::Feature(module.feature_id));
        glib::g_warning!(
            "stesura",
            "the {} module could not be installed: {fault:?}",
            module.feature_id
        );
        Err(fault)
    }
}
