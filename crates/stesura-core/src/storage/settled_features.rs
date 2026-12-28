//! The switches of the features that every book had before they got one (OPT-01).
//!
//! Poetry and Chapter Notes Pages were part of every book. Now that each has a switch, a
//! library from before keeps them on, and a new one starts with them off, as with every
//! other feature. Which of the two a library is can be told only the first time a build
//! with the switch opens it: from its first book on, a new library looks like an old one.

use std::fs;

use super::library_state::LibraryState;
use super::Library;
use crate::features::{FeatureRegistry, ONCE_ALWAYS_ON};
use crate::Result;

impl Library {
    /// Gives `state` the flag of each feature of `registry` that every book once had and
    /// that has none stored: on when this library was in use before, which a
    /// `library.toml` or anything in its `books` folder tells, off when it is new. A
    /// stored flag is the choice of the author and stays. Nothing is written: the caller
    /// saves the state when this returns `true`, which says that a flag was given.
    ///
    /// # Errors
    ///
    /// [`crate::Error::Io`] when the `books` folder cannot be read; `state` is unchanged.
    pub fn settle_features(
        &self,
        state: &mut LibraryState,
        registry: &FeatureRegistry,
    ) -> Result<bool> {
        let without_flag = |id: &&str| registry.get(id).is_some() && !state.features().has(id);
        let missing: Vec<&str> = ONCE_ALWAYS_ON
            .iter()
            .copied()
            .filter(without_flag)
            .collect();
        if missing.is_empty() {
            return Ok(false);
        }
        let was_in_use = state.is_stored() || fs::read_dir(&self.books)?.next().is_some();
        for id in missing {
            state.features_mut().set(registry, id, was_in_use)?;
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    /// The features of this build that every book once had.
    fn settled() -> Vec<&'static str> {
        let registry = FeatureRegistry::compiled();
        let ids = registry.descriptors().iter().map(|feature| feature.id);
        ids.filter(|id| ONCE_ALWAYS_ON.contains(id)).collect()
    }

    /// Reads, settles and saves the state, as a window does when it opens the library.
    fn open_window(library: &Library) -> LibraryState {
        let mut state = library.library_state().unwrap();
        let registry = FeatureRegistry::compiled();
        if library.settle_features(&mut state, &registry).unwrap() {
            library.save_library_state(&mut state).unwrap();
        }
        state
    }

    fn write_file(root: &Path, text: &str) {
        fs::write(root.join("library.toml"), text).unwrap();
    }

    fn assert_all(state: &LibraryState, on: bool) {
        for id in settled() {
            assert!(state.features().has(id), "{id} is recorded");
            assert_eq!(state.features().enabled(id), on, "{id}");
        }
    }

    #[test]
    fn a_new_library_starts_without_them_and_stays_so_after_its_first_book() {
        let (_root, library) = library();
        assert_all(&open_window(&library), false);
        library.create("Il ponte", "it-IT").unwrap();
        assert_all(&open_window(&library), false);
    }

    #[test]
    fn a_library_with_a_book_keeps_them_on() {
        let (_root, library) = library();
        library.create("Il ponte", "it-IT").unwrap();
        assert_all(&open_window(&library), true);
        assert_all(&library.library_state().unwrap(), true);
    }

    #[test]
    fn a_library_with_settings_and_no_book_keeps_them_on_with_its_other_flags() {
        let (root, library) = library();
        write_file(
            root.path(),
            "schema_version = 1\n\n[features]\nzz-other = true\n",
        );
        let state = open_window(&library);
        assert_all(&state, true);
        assert!(state.features().enabled("zz-other"));
        assert!(!state.features().has("zz-unknown"));
    }

    #[test]
    fn a_choice_of_the_author_stays() {
        let (_root, library) = library();
        library.create("Il ponte", "it-IT").unwrap();
        let mut state = open_window(&library);
        let registry = FeatureRegistry::compiled();
        for id in settled() {
            state.features_mut().set(&registry, id, false).unwrap();
        }
        library.save_library_state(&mut state).unwrap();
        let before = fs::read(library.folder().join("library.toml")).unwrap();
        assert_all(&open_window(&library), false);
        assert_eq!(
            fs::read(library.folder().join("library.toml")).unwrap(),
            before
        );
    }

    #[test]
    fn a_build_without_them_adds_no_flag() {
        let (_root, library) = library();
        let mut state = library.library_state().unwrap();
        let given = library.settle_features(&mut state, &FeatureRegistry::compiled());
        assert_eq!(given.unwrap(), !settled().is_empty());
        for id in ONCE_ALWAYS_ON {
            assert_eq!(state.features().has(id), settled().contains(id), "{id}");
        }
    }
}
