//! Where the font files of Stesura are.
//!
//! The screen and the Typst compiler read the same files, so a book looks the same
//! in both and on every computer. `data/fonts/README.md` lists them.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The folder in the installation, from the folder of the program.
const INSTALLED: &str = "../share/stesura/fonts";
/// The folder in the source tree, for a program that is not installed.
const SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fonts");

/// The family of a LitRPG box (`type.mono` of the design bible), on the screen and in
/// the template of the exported book.
pub const MONO_FAMILY: &str = "IBM Plex Mono";

/// The family of a screenplay, on the screen and in the PDF: ten characters to the
/// inch at twelve points.
pub const SCRIPT_FAMILY: &str = "Courier Prime";

/// The folder of the font files: that of the installation the running program
/// belongs to, or else that of the source it was built from. `None` when neither
/// exists, and then the fonts of the system stand in.
#[must_use]
pub fn directory() -> Option<PathBuf> {
    let installed = std::env::current_exe()
        .ok()
        .and_then(|program| Some(program.parent()?.join(INSTALLED)));
    installed
        .into_iter()
        .chain([PathBuf::from(SOURCE)])
        .find_map(|folder| folder.canonicalize().ok())
}

/// The folders of the fonts of the author and, inside the Flatpak, of those of the
/// computer: the ones the Typst compiler does not find by itself, because it runs without
/// the settings of the author. Only those that exist.
#[must_use]
pub fn installed_directories() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let data = data.or_else(|| Some(home.as_ref()?.join(".local/share")));
    let own = [
        data.map(|data| data.join("fonts")),
        home.map(|home| home.join(".fonts")),
    ];
    // Where Flatpak shows the fonts of the computer to every application.
    let shown =
        ["fonts", "local-fonts", "user-fonts"].map(|name| Path::new("/run/host").join(name));
    own.into_iter()
        .flatten()
        .chain(shown)
        .filter(|folder| folder.is_absolute() && folder.is_dir())
        .collect()
}

/// The font files in the folders of `directory`, one level deep, in the order of
/// their paths.
///
/// # Errors
///
/// The error of reading `directory` or one of its folders.
pub fn files(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    // One folder for each family; anything else beside them is documentation.
    for family in fs::read_dir(directory)? {
        let family = family?.path();
        if !family.is_dir() {
            continue;
        }
        for file in fs::read_dir(family)? {
            let file = file?.path();
            if file
                .extension()
                .is_some_and(|kind| kind == "ttf" || kind == "otf")
            {
                found.push(file);
            }
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::{directory, files};

    #[test]
    fn a_program_that_is_not_installed_finds_the_files_of_the_source() {
        let found = files(&directory().expect("the folder of the source")).unwrap();
        let named = |name: &str| found.iter().any(|file| file.ends_with(name));
        assert!(named("gelasio/Gelasio-BoldItalic.ttf"));
        assert!(named("ibm-plex-mono/IBMPlexMono-Regular.ttf"));
        assert!(named("tex-gyre-chorus/texgyrechorus-mediumitalic.otf"));
        assert!(found.len() >= 26, "{}", found.len());
    }
}
