//! The library-level settings file, `library.toml`, at the library root.
//!
//! Reading takes no lock and creates nothing: the file is replaced by an atomic
//! rename, so a reader sees one complete version or another. Writers serialize
//! on an advisory lock on `.library-lock`, independent of the per-book locks,
//! and never overwrite bytes they have not read.

use super::{settings_file, sync_directory, Library};
use crate::features::FeatureStates;
use crate::{Error, Result};
use fault::FaultPoint;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};

const FILE_NAME: &str = "library.toml";
const LOCK_NAME: &str = ".library-lock";
const SCHEMA_VERSION: u32 = 1;

/// The library-level settings read from `library.toml`, with the bytes they
/// were read from. The default is the state of a library with no file.
#[derive(Clone, Debug, Default)]
pub struct LibraryState {
    features: FeatureStates,
    /// The bytes on disk when read; `None` when there was no file.
    baseline: Option<Vec<u8>>,
}

impl LibraryState {
    /// The stored feature flags, including IDs this build does not register.
    pub fn features(&self) -> &FeatureStates {
        &self.features
    }

    /// The flags, for changing them in memory. Nothing is written.
    pub fn features_mut(&mut self) -> &mut FeatureStates {
        &mut self.features
    }

    /// Whether the state was read from a file, or written to one.
    pub(super) fn is_stored(&self) -> bool {
        self.baseline.is_some()
    }
}

/// The accepted and written shape of the file. An unknown top-level key is refused.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LibraryFile {
    schema_version: u32,
    #[serde(default)]
    features: BTreeMap<String, bool>,
}

impl Library {
    /// Reads `library.toml` at the library root. Takes no lock and creates
    /// nothing. A missing file gives [`LibraryState::default`].
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the entry is not a regular file (symlink,
    ///   directory, FIFO), or its content is not UTF-8, not valid TOML, has a
    ///   missing or unsupported `schema_version`, an unknown top-level key or a
    ///   non-boolean feature value. The file is not touched and the parser text
    ///   is dropped.
    /// - [`Error::Io`]: the read failed for another reason.
    pub fn library_state(&self) -> Result<LibraryState> {
        let path = self.root.join(FILE_NAME);
        // Checked before opening: a symlink must not be followed and opening a
        // FIFO would block.
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_file() => {}
            Ok(_) => return Err(Error::InvalidRegistry),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(LibraryState::default());
            }
            Err(error) => return Err(error.into()),
        }
        parse(fs::read(&path)?)
    }

    /// Writes `state` to `library.toml` under the library lock: reads the file
    /// again, validates it as [`Library::library_state`] does, compares its
    /// bytes with those `state` was read from and replaces it atomically and
    /// durably. Unchanged bytes are not rewritten; only the directory is
    /// synced. On success `state` takes the written bytes as its baseline; on
    /// any error it is left as it was.
    ///
    /// Blocks while another handle or process holds the lock, which
    /// coordinates Stesura processes only, not external editors.
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidRegistry`]: the file on disk is damaged, or
    ///   `.library-lock` is not a regular file. Nothing is written.
    /// - [`Error::ExternalChange`]: the file was created, changed or removed
    ///   since `state` was read. The external bytes are kept.
    /// - [`Error::Serialization`]: the state could not be serialised. Nothing
    ///   is written.
    /// - [`Error::Io`]: lock, write, rename or sync failed. The old file or the
    ///   complete new one is on disk. After a failure that follows the rename,
    ///   `state` is stale and must be read again.
    pub fn save_library_state(&self, state: &mut LibraryState) -> Result<()> {
        let lock_path = self.root.join(LOCK_NAME);
        match fs::symlink_metadata(&lock_path) {
            Ok(metadata) if !metadata.file_type().is_file() => {
                return Err(Error::InvalidRegistry);
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        // Held until the end of this function.
        let _lock = self.root.lock(&lock_path, settings_file::LOCK_ROLE)?;

        if self.library_state()?.baseline != state.baseline {
            return Err(Error::ExternalChange);
        }
        let file = LibraryFile {
            schema_version: SCHEMA_VERSION,
            features: state.features.stored().clone(),
        };
        let bytes = toml::to_string_pretty(&file)
            .map_err(|_| Error::Serialization)?
            .into_bytes();
        if state.baseline.as_ref() != Some(&bytes) {
            // Not `prepared_file`: the write and the sync are separate
            // interruption points. An early return removes the temporary file.
            let mut temp = tempfile::NamedTempFile::new_in(&*self.root)?;
            temp.write_all(&bytes)?;
            fault::reach(FaultPoint::TempWritten)?;
            temp.as_file().sync_all()?;
            fault::reach(FaultPoint::TempSynced)?;
            temp.persist(self.root.join(FILE_NAME))
                .map_err(|error| error.error)?;
            fault::reach(FaultPoint::Published)?;
        }
        sync_directory(&self.root)?;
        fault::reach(FaultPoint::DirectorySynced)?;
        state.baseline = Some(bytes);
        Ok(())
    }
}

/// Validates the bytes of a `library.toml` and keeps them as the baseline.
fn parse(bytes: Vec<u8>) -> Result<LibraryState> {
    let source = std::str::from_utf8(&bytes).map_err(|_| Error::InvalidRegistry)?;
    let file: LibraryFile = toml::from_str(source).map_err(|_| Error::InvalidRegistry)?;
    if file.schema_version != SCHEMA_VERSION {
        return Err(Error::InvalidRegistry);
    }
    Ok(LibraryState {
        features: FeatureStates::from_stored(file.features),
        baseline: Some(bytes),
    })
}

/// Test-only fault points of the registry write, one after each durable step.
/// Call sites read `fault::reach(..)?;` so that the early return stays visible.
/// Outside `cfg(test)` `reach` is an empty `Ok(())`.
mod fault {
    use std::io;

    #[cfg(test)]
    use std::cell::Cell;

    #[derive(Clone, Copy, Debug)]
    pub(super) enum FaultPoint {
        TempWritten,
        TempSynced,
        Published,
        DirectorySynced,
    }

    #[cfg(test)]
    thread_local! {
        static ARMED: Cell<Option<FaultPoint>> = const { Cell::new(None) };
    }

    /// Makes the next `reach` of `point` on this thread fail, once.
    #[cfg(test)]
    pub(super) fn fail_at(point: FaultPoint) {
        ARMED.set(Some(point));
    }

    /// Reports that the effect named by `point` has happened.
    ///
    /// # Errors
    /// Only in tests: an injected `io::Error` at the armed point.
    pub(super) fn reach(point: FaultPoint) -> io::Result<()> {
        #[cfg(test)]
        if ARMED.get().is_some_and(|armed| armed as u8 == point as u8) {
            ARMED.set(None);
            return Err(io::Error::other("injected"));
        }
        #[cfg(not(test))]
        let _ = point;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::Library;
    use super::fault::{self, FaultPoint};
    use super::LibraryState;
    use crate::features::{FeatureRegistry, FeatureStates};
    use crate::Error;
    use std::collections::BTreeMap;
    use std::fs::{self, TryLockError};
    use std::os::unix::fs::{symlink, PermissionsExt};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::{mpsc, Barrier};
    use std::thread;
    use std::time::{Duration, Instant, SystemTime};

    const VALID: &str = "schema_version = 1\n[features]\nfixture = true\n";

    fn library() -> (tempfile::TempDir, Library) {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        (root, library)
    }

    /// Names and modification times of the entries directly below `root`.
    fn entries(root: &Path) -> BTreeMap<PathBuf, SystemTime> {
        fs::read_dir(root)
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                let modified = fs::symlink_metadata(&path).unwrap().modified().unwrap();
                (path, modified)
            })
            .collect()
    }

    fn states(values: &[(&str, bool)]) -> FeatureStates {
        FeatureStates::from_stored(
            values
                .iter()
                .map(|(id, on)| ((*id).to_owned(), *on))
                .collect(),
        )
    }

    fn assert_refused(library: &Library, case: &str) {
        let Err(error) = library.library_state() else {
            panic!("{case}: accepted");
        };
        assert!(matches!(error, Error::InvalidRegistry), "{case}: {error:?}");
        assert_eq!(
            error.to_string(),
            "the library settings file cannot be trusted"
        );
        assert_eq!(format!("{error:?}"), "InvalidRegistry");
    }

    #[test]
    fn missing_file_is_the_default_and_nothing_is_created() {
        let (root, library) = library();
        let before = entries(root.path());

        let state = library.library_state().unwrap();

        assert_eq!(state.features(), &FeatureStates::default());
        assert_eq!(state.baseline, None);
        assert_eq!(entries(root.path()), before);
        assert!(!root.path().join("library.toml").exists());
        assert!(!root.path().join(".library-lock").exists());
    }

    #[test]
    fn damaged_content_is_refused_and_left_as_it_was() {
        let cases: [(&str, &[u8]); 9] = [
            ("empty", b""),
            ("not toml", b"not = [toml"),
            ("not utf-8", &[0xff, 0xfe]),
            ("no version", b"[features]\nfixture = true\n"),
            ("version 0", b"schema_version = 0\n"),
            ("version 2", b"schema_version = 2\n"),
            ("unknown key", b"schema_version = 1\ntheme = \"dark\"\n"),
            (
                "string value",
                b"schema_version = 1\n[features]\nfixture = \"yes\"\n",
            ),
            (
                "integer value",
                b"schema_version = 1\n[features]\nfixture = 1\n",
            ),
        ];
        for (case, bytes) in cases {
            let (root, library) = library();
            let path = root.path().join("library.toml");
            fs::write(&path, bytes).unwrap();

            assert_refused(&library, case);

            assert_eq!(fs::read(&path).unwrap(), bytes, "{case}");
            assert!(!root.path().join(".library-lock").exists(), "{case}");
        }
    }

    #[test]
    fn valid_files_are_read_with_every_stored_id() {
        let (root, library) = library();
        let path = root.path().join("library.toml");
        let registry = FeatureRegistry::compiled();

        fs::write(&path, "schema_version = 1\n").unwrap();
        let state = library.library_state().unwrap();
        assert_eq!(state.features(), &FeatureStates::default());

        fs::write(&path, VALID).unwrap();
        let state = library.library_state().unwrap();
        assert!(state.features().enabled("fixture"));
        assert_eq!(
            registry.is_enabled(state.features(), "fixture"),
            cfg!(feature = "fixture")
        );
        assert_eq!(state.baseline.as_deref(), Some(VALID.as_bytes()));

        let source = format!("{VALID}future-thing = false\n");
        fs::write(&path, source).unwrap();
        let state = library.library_state().unwrap();
        assert_eq!(
            state.features(),
            &states(&[("fixture", true), ("future-thing", false)])
        );
    }

    #[test]
    fn a_symlink_or_directory_is_refused() {
        let outside = tempfile::tempdir().unwrap();
        let target = outside.path().join("target.toml");
        fs::write(&target, VALID).unwrap();
        for case in ["symlink", "dangling symlink", "directory"] {
            let (root, library) = library();
            let path = root.path().join("library.toml");
            match case {
                "symlink" => symlink(&target, &path).unwrap(),
                "dangling symlink" => symlink(outside.path().join("absent"), &path).unwrap(),
                _ => fs::create_dir(&path).unwrap(),
            }

            assert_refused(&library, case);

            assert!(!root.path().join(".library-lock").exists(), "{case}");
        }
        assert_eq!(fs::read_to_string(&target).unwrap(), VALID);
        assert!(!outside.path().join("absent").exists());
    }

    #[test]
    fn a_fifo_is_refused_without_being_opened() {
        let (root, library) = library();
        let status = Command::new("mkfifo")
            .arg(root.path().join("library.toml"))
            .status()
            .unwrap();
        assert!(status.success());
        // Opening a FIFO with no writer blocks, so the read runs aside and a
        // regression fails after the watchdog delay instead of hanging.
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || sender.send(library.library_state().map(drop)));

        let result = receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("library_state blocked on a FIFO");

        assert!(matches!(result, Err(Error::InvalidRegistry)), "{result:?}");
    }

    #[test]
    fn listing_ignores_the_library_level_files() {
        let (root, library) = library();
        let id = library.create("Book", "en").unwrap().manifest.book.id;
        for name in ["library.toml", ".library-lock", ".tmpAb12Cd"] {
            fs::write(root.path().join(name), "stray").unwrap();
        }

        let listing = library.list().unwrap();

        let ids: Vec<_> = listing.books.iter().map(|b| b.manifest.book.id).collect();
        assert_eq!(ids, [id]);
        assert!(listing.damaged.is_empty());
    }

    #[test]
    fn the_file_is_read_below_the_root_as_it_was_given() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("library.toml"), VALID).unwrap();
        let mut slashed = root.path().as_os_str().to_owned();
        slashed.push("/");
        // Up to `/` from the working directory, then down to the temporary one,
        // so that the test does not change the process-wide directory.
        let mut relative: PathBuf = std::env::current_dir()
            .unwrap()
            .components()
            .skip(1)
            .map(|_| "..")
            .collect();
        relative.push(root.path().strip_prefix("/").unwrap());

        for given in [root.path(), Path::new(&slashed), &relative] {
            let state = Library::open(given).unwrap().library_state().unwrap();

            assert!(state.features().enabled("fixture"), "{given:?}");
        }
    }

    const LOCK: &str = ".library-lock";

    fn names(root: &Path) -> Vec<String> {
        entries(root)
            .keys()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    fn read_with(library: &Library, values: &[(&str, bool)]) -> LibraryState {
        let mut state = library.library_state().unwrap();
        *state.features_mut() = states(values);
        state
    }

    fn on_disk(library: &Library) -> FeatureStates {
        library.library_state().unwrap().features().clone()
    }

    /// Whether nothing holds the library lock.
    ///
    /// Retries for a bounded time while the lock is busy: a child that another
    /// test is spawning holds a copy of every descriptor between fork and exec,
    /// which keeps a released lock busy for that long. A lock that is really
    /// still held stays busy past the deadline.
    fn lock_is_free(root: &Path) -> bool {
        let file = fs::File::open(root.join(LOCK)).unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        // Ends on the first answer that is not "busy", or at the deadline.
        loop {
            match file.try_lock() {
                Ok(()) => return true,
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(_) => return false,
            }
        }
    }

    #[test]
    fn a_held_lock_is_not_reported_free() {
        let root = tempfile::tempdir().unwrap();
        let holder = fs::File::create(root.path().join(LOCK)).unwrap();
        holder.lock().unwrap();

        assert!(!lock_is_free(root.path()));

        drop(holder);
        assert!(lock_is_free(root.path()));
    }

    #[test]
    fn the_first_save_creates_the_file_and_an_unchanged_save_keeps_its_bytes() {
        let (root, library) = library();
        let path = root.path().join("library.toml");
        let mut state = read_with(&library, &[("fixture", true)]);

        library.save_library_state(&mut state).unwrap();

        let written = fs::read_to_string(&path).unwrap();
        assert!(written.contains("schema_version = 1"), "{written}");
        assert!(written.contains("fixture = true"), "{written}");
        assert_eq!(names(root.path()), [LOCK, "books", "library.toml"]);
        assert_eq!(&on_disk(&library), state.features());

        library.save_library_state(&mut state).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), written);
        assert!(lock_is_free(root.path()));
    }

    #[test]
    fn unknown_ids_are_kept_sorted_and_comments_are_dropped() {
        let (root, library) = library();
        let path = root.path().join("library.toml");
        fs::write(
            &path,
            "# mine\nschema_version = 1\n[features]\nzeta = true\nfuture-thing = false\n",
        )
        .unwrap();
        let mut state = read_with(
            &library,
            &[("fixture", true), ("future-thing", false), ("zeta", true)],
        );

        library.save_library_state(&mut state).unwrap();

        let written = fs::read_to_string(&path).unwrap();
        assert!(!written.contains('#'), "{written}");
        let positions = ["fixture = true", "future-thing = false", "zeta = true"]
            .map(|line| written.find(line).expect(line));
        assert!(positions.is_sorted(), "{written}");
    }

    #[test]
    fn an_external_change_is_kept_and_a_re_read_allows_the_save() {
        const OTHER: &str = "schema_version = 1\n[features]\nother = true\n";
        for (case, initial, external) in [
            ("overwritten", Some(VALID), Some(OTHER)),
            ("deleted", Some(VALID), None),
            ("created", None, Some(OTHER)),
        ] {
            let (root, library) = library();
            let path = root.path().join("library.toml");
            if let Some(bytes) = initial {
                fs::write(&path, bytes).unwrap();
            }
            let mut state = read_with(&library, &[("mine", true)]);
            match external {
                Some(bytes) => fs::write(&path, bytes).unwrap(),
                None => fs::remove_file(&path).unwrap(),
            }

            let result = library.save_library_state(&mut state);

            assert!(
                matches!(result, Err(Error::ExternalChange)),
                "{case}: {result:?}"
            );
            assert_eq!(
                fs::read_to_string(&path).ok().as_deref(),
                external,
                "{case}"
            );
            assert!(names(root.path()).iter().all(|n| !n.starts_with(".tmp")));
            assert!(lock_is_free(root.path()), "{case}");

            let mut state = read_with(&library, &[("mine", true)]);
            library.save_library_state(&mut state).unwrap();
            assert_eq!(on_disk(&library), states(&[("mine", true)]), "{case}");
        }
    }

    #[test]
    fn a_file_damaged_after_the_read_is_refused_and_left_as_it_was() {
        for damaged in ["not = [toml", "schema_version = 2\n"] {
            let (root, library) = library();
            let path = root.path().join("library.toml");
            fs::write(&path, VALID).unwrap();
            let mut state = read_with(&library, &[("mine", true)]);
            fs::write(&path, damaged).unwrap();

            let result = library.save_library_state(&mut state);

            assert!(matches!(result, Err(Error::InvalidRegistry)), "{result:?}");
            assert_eq!(fs::read_to_string(&path).unwrap(), damaged);
            assert_eq!(state.features(), &states(&[("mine", true)]));
            assert_eq!(state.baseline.as_deref(), Some(VALID.as_bytes()));
            assert!(lock_is_free(root.path()));
        }
    }

    #[test]
    fn a_lock_entry_that_is_not_a_regular_file_is_refused_before_writing() {
        for case in ["symlink", "directory"] {
            let (root, library) = library();
            let outside = tempfile::tempdir().unwrap();
            let target = outside.path().join("target");
            let lock = root.path().join(LOCK);
            match case {
                "symlink" => symlink(&target, &lock).unwrap(),
                _ => fs::create_dir(&lock).unwrap(),
            }
            let mut state = read_with(&library, &[("mine", true)]);

            let result = library.save_library_state(&mut state);

            assert!(
                matches!(result, Err(Error::InvalidRegistry)),
                "{case}: {result:?}"
            );
            assert!(!root.path().join("library.toml").exists(), "{case}");
            assert!(!target.exists(), "{case}");
            assert!(library.library_state().is_ok(), "{case}");
        }
    }

    #[test]
    fn a_failed_write_keeps_the_old_file_and_the_retry_succeeds() {
        let (root, library) = library();
        let path = root.path().join("library.toml");
        fs::write(&path, VALID).unwrap();
        let mut state = read_with(&library, &[("mine", true)]);
        // The lock exists already, so the failure is in the write itself.
        fs::write(root.path().join(LOCK), "").unwrap();
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o500)).unwrap();
        if fs::write(root.path().join("probe"), "").is_ok() {
            fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
            eprintln!("skipped: permissions are not enforced for this user");
            return;
        }

        let result = library.save_library_state(&mut state);
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();

        assert!(matches!(result, Err(Error::Io(_))), "{result:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), VALID);
        assert_eq!(names(root.path()), [LOCK, "books", "library.toml"]);
        assert!(lock_is_free(root.path()));
        library.save_library_state(&mut state).unwrap();
        assert_eq!(on_disk(&library), states(&[("mine", true)]));
    }

    #[test]
    fn an_interruption_after_any_step_leaves_a_complete_file() {
        use FaultPoint::{DirectorySynced, Published, TempSynced, TempWritten};
        for (point, published) in [
            (TempWritten, false),
            (TempSynced, false),
            (Published, true),
            (DirectorySynced, true),
        ] {
            let (root, library) = library();
            fs::write(root.path().join("library.toml"), VALID).unwrap();
            let mut state = read_with(&library, &[("mine", true)]);
            fault::fail_at(point);

            let result = library.save_library_state(&mut state);

            assert!(matches!(result, Err(Error::Io(_))), "{point:?}: {result:?}");
            let expected = if published { "mine" } else { "fixture" };
            assert_eq!(on_disk(&library), states(&[(expected, true)]), "{point:?}");
            assert_eq!(state.baseline.as_deref(), Some(VALID.as_bytes()));
            assert!(lock_is_free(root.path()), "{point:?}");
        }
    }

    #[test]
    fn a_stray_temporary_file_is_ignored() {
        let (root, library) = library();
        fs::write(root.path().join(".tmpAb12Cd"), "schema_ver").unwrap();
        let mut state = read_with(&library, &[("mine", true)]);

        library.save_library_state(&mut state).unwrap();

        assert_eq!(on_disk(&library), states(&[("mine", true)]));
        assert!(library.list().unwrap().books.is_empty());
        assert!(library.list().unwrap().damaged.is_empty());
    }

    #[test]
    fn a_save_waits_for_the_library_lock() {
        let (root, library) = library();
        let holder = fs::File::create(root.path().join(LOCK)).unwrap();
        holder.lock().unwrap();
        let mut state = read_with(&library, &[("mine", true)]);
        let (sender, receiver) = mpsc::channel();
        let worker = thread::spawn(move || {
            sender.send(library.save_library_state(&mut state)).unwrap();
        });

        assert!(receiver.recv_timeout(Duration::from_millis(300)).is_err());
        drop(holder);

        receiver
            .recv_timeout(Duration::from_secs(10))
            .unwrap()
            .unwrap();
        worker.join().unwrap();
    }

    #[test]
    fn concurrent_saves_from_one_baseline_never_lose_an_update() {
        for round in 0..50 {
            let (root, library) = library();
            let barrier = Barrier::new(2);
            let results = thread::scope(|scope| {
                let workers = ["fixture", "local-only"].map(|id| {
                    let mut state = read_with(&library, &[(id, true)]);
                    let handle = Library::open(root.path()).unwrap();
                    let barrier = &barrier;
                    scope.spawn(move || {
                        barrier.wait();
                        (id, handle.save_library_state(&mut state))
                    })
                });
                workers.map(|worker| worker.join().unwrap())
            });

            let winners: Vec<_> = results.iter().filter(|(_, r)| r.is_ok()).collect();
            assert_eq!(winners.len(), 1, "round {round}: {results:?}");
            assert!(results
                .iter()
                .any(|(_, r)| matches!(r, Err(Error::ExternalChange))));
            assert_eq!(on_disk(&library), states(&[(winners[0].0, true)]));
        }
    }

    #[test]
    fn the_library_lock_and_a_book_lock_are_independent() {
        let (root, library) = library();
        let mut book = library.create("Book", "en").unwrap();
        let mut state = read_with(&library, &[("mine", true)]);
        let (sender, receiver) = mpsc::channel();

        let book_lock = library.lock_book(book.manifest.book.id).unwrap();
        let (handle, done) = (library.clone(), sender.clone());
        thread::spawn(move || done.send(handle.save_library_state(&mut state)));
        receiver
            .recv_timeout(Duration::from_secs(10))
            .unwrap()
            .unwrap();
        drop(book_lock);

        let holder = fs::File::open(root.path().join(LOCK)).unwrap();
        holder.lock().unwrap();
        thread::spawn(move || sender.send(library.save(&mut book, "Text")));
        receiver
            .recv_timeout(Duration::from_secs(10))
            .unwrap()
            .unwrap();
    }
}
