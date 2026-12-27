//! Command-line parsing and the `--library-dir` root (FR-72, FR-73, spec 5.1.10).
//!
//! `parse` is pure with respect to the file system: it only reads metadata,
//! never creates, writes or removes anything, so a rejected command line leaves
//! the disk untouched. Creating the library at the validated directory is the
//! caller's job.

use gettextrs::gettext;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What the command line asks the binary to do.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LaunchOptions {
    /// `stesura`: run on the default development library.
    Default,
    /// `stesura --library-dir DIR`: run on a new library created at the directory.
    LibraryDir(PathBuf),
    /// `stesura --smoke [--expect-locale it]`.
    Smoke { expect_italian: bool },
    /// `stesura --check-library-folder DIR`: DIR must exist and be empty.
    CheckLibraryFolder(PathBuf),
    /// `stesura --keyboard-smoke LIBRARY-DIR REPORT`: both paths must not exist.
    KeyboardSmoke { library: PathBuf, report: PathBuf },
    /// `stesura --measure-editor FIXTURE REPORT`: REPORT must not exist.
    #[cfg(feature = "fixture")]
    MeasureEditor { fixture: PathBuf, report: PathBuf },
}

/// Why a command line was rejected. Every variant means: print the usage text
/// and exit with status 1, with nothing touched.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum UsageError {
    /// An unknown option, a missing or surplus argument.
    Unknown,
    /// The path to create is not absolute.
    Relative,
    /// The path to create already exists.
    Exists,
    /// The final component of the path is a symbolic link (also a dangling one).
    Symlink,
    /// The parent directory of the path does not exist or is not a directory.
    NoParent,
    /// The file system refused to answer about the path.
    Inaccessible,
}

/// Parses the command line (`args` includes the program name as its first item).
///
/// # Errors
///
/// Returns a [`UsageError`] for an unknown or incomplete command line and for
/// a path that is not acceptable as a new directory or file (see
/// [`require_new_directory`] and [`require_absent`]). Nothing is created,
/// written or removed on any path, error or not.
pub(crate) fn parse<S: AsRef<str>>(args: &[S]) -> Result<LaunchOptions, UsageError> {
    let rest: Vec<&str> = args.iter().skip(1).map(AsRef::as_ref).collect();
    match rest.as_slice() {
        [] => Ok(LaunchOptions::Default),
        ["--library-dir", directory] => {
            let directory = PathBuf::from(directory);
            require_new_directory(&directory)?;
            Ok(LaunchOptions::LibraryDir(directory))
        }
        ["--smoke"] => Ok(LaunchOptions::Smoke {
            expect_italian: false,
        }),
        ["--smoke", "--expect-locale", "it"] => Ok(LaunchOptions::Smoke {
            expect_italian: true,
        }),
        ["--check-library-folder", directory] => {
            Ok(LaunchOptions::CheckLibraryFolder(PathBuf::from(directory)))
        }
        ["--keyboard-smoke", library, report] => {
            let (library, report) = (PathBuf::from(library), PathBuf::from(report));
            require_absent(&library)?;
            require_absent(&report)?;
            Ok(LaunchOptions::KeyboardSmoke { library, report })
        }
        #[cfg(feature = "fixture")]
        ["--measure-editor", fixture, report] => {
            let report = PathBuf::from(report);
            require_absent(&report)?;
            Ok(LaunchOptions::MeasureEditor {
                fixture: PathBuf::from(fixture),
                report,
            })
        }
        _ => Err(UsageError::Unknown),
    }
}

/// Accepts a directory that can be created: absolute, not a symbolic link, not
/// existing, with an existing parent directory.
///
/// The link check comes before the existence check because `Path::exists`
/// follows links and would call a dangling link "absent".
fn require_new_directory(directory: &Path) -> Result<(), UsageError> {
    if !directory.is_absolute() {
        return Err(UsageError::Relative);
    }
    require_absent(directory)?;
    let Some(parent) = directory.parent() else {
        return Err(UsageError::NoParent);
    };
    match fs::metadata(parent) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(UsageError::NoParent),
        Err(error) if error.kind() == ErrorKind::NotFound => Err(UsageError::NoParent),
        // A parent that is a file makes the lookup fail with NotADirectory.
        Err(error) if error.kind() == ErrorKind::NotADirectory => Err(UsageError::NoParent),
        Err(_) => Err(UsageError::Inaccessible),
    }
}

/// Accepts a path that names nothing at all, links included, without following
/// a final symbolic link.
fn require_absent(path: &Path) -> Result<(), UsageError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(UsageError::Symlink),
        Ok(_) => Err(UsageError::Exists),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        // A missing parent on the way surfaces as NotFound; a file on the way as NotADirectory.
        Err(error) if error.kind() == ErrorKind::NotADirectory => Ok(()),
        Err(_) => Err(UsageError::Inaccessible),
    }
}

/// The usage text printed (on stderr, exit status 1) for any [`UsageError`].
/// It lists every option of spec 5.1.10; `--measure-editor` only appears in a
/// build with the test-only `fixture` feature.
pub(crate) fn usage() -> String {
    #[cfg(not(feature = "fixture"))]
    let text = gettext(
        "Usage: stesura [--library-dir DIR | --smoke [--expect-locale it] | --check-library-folder DIR | --keyboard-smoke LIBRARY-DIR REPORT]",
    );
    #[cfg(feature = "fixture")]
    let text = gettext(
        "Usage: stesura [--library-dir DIR | --smoke [--expect-locale it] | --check-library-folder DIR | --keyboard-smoke LIBRARY-DIR REPORT | --measure-editor FIXTURE REPORT]",
    );
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_string()).collect()
    }

    fn listing(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn temp() -> tempfile_dir::Dir {
        tempfile_dir::Dir::new()
    }

    /// A unique scratch directory removed on drop (no extra dependency).
    mod tempfile_dir {
        use std::path::{Path, PathBuf};
        use std::sync::atomic::{AtomicU32, Ordering};

        static NEXT: AtomicU32 = AtomicU32::new(0);

        pub struct Dir(PathBuf);

        impl Dir {
            pub fn new() -> Self {
                let path = std::env::temp_dir().join(format!(
                    "stesura-library-dir-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                std::fs::create_dir(&path).unwrap();
                Dir(path)
            }
            pub fn path(&self) -> &Path {
                &self.0
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    #[test]
    fn no_arguments_run_the_default_library() {
        assert_eq!(parse(&args(&["stesura"])), Ok(LaunchOptions::Default));
    }

    #[test]
    fn library_dir_in_an_existing_parent_is_accepted() {
        let dir = temp();
        let target = dir.path().join("new");
        let command = args(&["stesura", "--library-dir", target.to_str().unwrap()]);
        assert_eq!(
            parse(&command),
            Ok(LaunchOptions::LibraryDir(target.clone()))
        );
        assert!(!target.exists());
    }

    #[test]
    fn existing_library_dir_is_rejected_and_untouched() {
        let dir = temp();
        let target = dir.path().join("there");
        fs::create_dir(&target).unwrap();
        let before = listing(dir.path());
        let command = args(&["stesura", "--library-dir", target.to_str().unwrap()]);
        assert_eq!(parse(&command), Err(UsageError::Exists));
        assert_eq!(listing(dir.path()), before);
        assert!(listing(&target).is_empty());
    }

    #[test]
    fn relative_library_dir_is_rejected() {
        let command = args(&["stesura", "--library-dir", "relative/new"]);
        assert_eq!(parse(&command), Err(UsageError::Relative));
    }

    #[test]
    fn missing_parent_is_rejected_and_nothing_is_created() {
        let dir = temp();
        let target = dir.path().join("absent").join("new");
        let before = listing(dir.path());
        let command = args(&["stesura", "--library-dir", target.to_str().unwrap()]);
        assert_eq!(parse(&command), Err(UsageError::NoParent));
        assert_eq!(listing(dir.path()), before);
    }

    #[test]
    fn parent_that_is_a_file_is_rejected() {
        let dir = temp();
        let file = dir.path().join("file");
        fs::write(&file, "x").unwrap();
        let target = file.join("new");
        let command = args(&["stesura", "--library-dir", target.to_str().unwrap()]);
        assert_eq!(parse(&command), Err(UsageError::NoParent));
    }

    #[test]
    fn symlink_final_component_is_rejected_even_when_dangling() {
        let dir = temp();
        let real = dir.path().join("real");
        fs::create_dir(&real).unwrap();
        let live = dir.path().join("live");
        let dangling = dir.path().join("dangling");
        symlink(&real, &live).unwrap();
        symlink(dir.path().join("nowhere"), &dangling).unwrap();
        for link in [live, dangling] {
            let command = args(&["stesura", "--library-dir", link.to_str().unwrap()]);
            assert_eq!(parse(&command), Err(UsageError::Symlink));
        }
    }

    #[test]
    fn library_dir_without_a_value_or_with_surplus_is_unknown() {
        assert_eq!(
            parse(&args(&["stesura", "--library-dir"])),
            Err(UsageError::Unknown)
        );
        let command = args(&["stesura", "--library-dir", "/a", "/b"]);
        assert_eq!(parse(&command), Err(UsageError::Unknown));
    }

    #[test]
    fn smoke_forms() {
        let smoke = LaunchOptions::Smoke {
            expect_italian: false,
        };
        assert_eq!(parse(&args(&["stesura", "--smoke"])), Ok(smoke));
        let italian = args(&["stesura", "--smoke", "--expect-locale", "it"]);
        assert_eq!(
            parse(&italian),
            Ok(LaunchOptions::Smoke {
                expect_italian: true
            })
        );
        let other = args(&["stesura", "--smoke", "--expect-locale", "fr"]);
        assert_eq!(parse(&other), Err(UsageError::Unknown));
    }

    #[test]
    fn keyboard_smoke_needs_two_paths_and_a_new_library() {
        let dir = temp();
        let library = dir.path().join("lib");
        let report = dir.path().join("report.txt");
        let command = args(&[
            "stesura",
            "--keyboard-smoke",
            library.to_str().unwrap(),
            report.to_str().unwrap(),
        ]);
        assert_eq!(
            parse(&command),
            Ok(LaunchOptions::KeyboardSmoke {
                library: library.clone(),
                report
            })
        );
        fs::create_dir(&library).unwrap();
        assert_eq!(parse(&command), Err(UsageError::Exists));
        let short = args(&["stesura", "--keyboard-smoke", library.to_str().unwrap()]);
        assert_eq!(parse(&short), Err(UsageError::Unknown));
    }

    #[test]
    fn unknown_option_is_rejected() {
        assert_eq!(
            parse(&args(&["stesura", "--nope"])),
            Err(UsageError::Unknown)
        );
        assert_eq!(
            parse(&args(&["stesura", "extra"])),
            Err(UsageError::Unknown)
        );
    }

    #[cfg(not(feature = "fixture"))]
    #[test]
    fn measure_editor_is_unknown_without_the_fixture_feature() {
        let command = args(&["stesura", "--measure-editor", "/f", "/r"]);
        assert_eq!(parse(&command), Err(UsageError::Unknown));
        assert!(!usage().contains("--measure-editor"));
    }

    #[cfg(feature = "fixture")]
    #[test]
    fn measure_editor_needs_a_new_report() {
        let dir = temp();
        let report = dir.path().join("report.txt");
        let command = args(&[
            "stesura",
            "--measure-editor",
            "/fixture",
            report.to_str().unwrap(),
        ]);
        let expected = LaunchOptions::MeasureEditor {
            fixture: PathBuf::from("/fixture"),
            report: report.clone(),
        };
        assert_eq!(parse(&command), Ok(expected));
        fs::write(&report, "x").unwrap();
        assert_eq!(parse(&command), Err(UsageError::Exists));
        assert!(usage().contains("--measure-editor FIXTURE REPORT"));
    }

    #[test]
    fn usage_lists_every_option() {
        let text = usage();
        for option in [
            "--library-dir DIR",
            "--smoke [--expect-locale it]",
            "--check-library-folder DIR",
            "--keyboard-smoke LIBRARY-DIR REPORT",
        ] {
            assert!(text.contains(option), "usage lacks {option}");
        }
    }
}
