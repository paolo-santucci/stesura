//! Where an exported file goes, and what the author agreed to there.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The file to write, with the consent it was chosen with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destination {
    path: PathBuf,
    replaces: bool,
}

impl Destination {
    /// The path as the author chose it just now, in a file chooser that asks
    /// before it returns the name of an existing file. What is there now may be
    /// replaced; a file that appears later was never agreed to and may not.
    #[must_use]
    pub fn chosen(path: PathBuf) -> Self {
        // A link that leads nowhere is something that is there too.
        let replaces = fs::symlink_metadata(&path).is_ok();
        Self { path, replaces }
    }

    /// The chosen path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Puts `bytes` there, durably. Either all of them are at the path
    /// afterwards, or what was there before still is.
    ///
    /// A new file is created directly at the path, and only if nothing is there:
    /// the document portal of Flatpak has no other way to refuse an existing
    /// name. A replacement is written beside the old file and renamed over it.
    ///
    /// # Errors
    /// [`io::ErrorKind::AlreadyExists`] when a file appeared at the path since it
    /// was chosen, and any other failure of the file system.
    pub(super) fn publish(&self, bytes: &[u8]) -> io::Result<()> {
        if self.replaces {
            self.replace(bytes)
        } else {
            self.create(bytes)
        }
    }

    /// Takes away the file that [`Destination::publish`] put there, unless another was
    /// there before: that one is gone, and the new one is better than nothing.
    pub(super) fn withdraw(&self) {
        if !self.replaces {
            // The error that made the caller take the file back tells the author more.
            let _ = fs::remove_file(&self.path);
        }
    }

    fn create(&self, bytes: &[u8]) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&self.path)?;
        let written = file.write_all(bytes).and_then(|()| file.sync_all());
        if written.is_err() {
            // The file is ours and incomplete. The first error is the one that
            // tells the author something.
            let _ = fs::remove_file(&self.path);
        }
        written
    }

    fn replace(&self, bytes: &[u8]) -> io::Result<()> {
        // A link stays a link: the file it leads to is replaced.
        let target = match fs::canonicalize(&self.path) {
            // The old file went away meanwhile: nothing is left to replace.
            Err(error) if error.kind() == io::ErrorKind::NotFound => return self.create(bytes),
            found => found?,
        };
        let directory = target.parent().unwrap_or(Path::new("/"));
        let mut beside = tempfile::Builder::new()
            .prefix(".stesura-")
            .suffix(".part")
            .tempfile_in(directory)?;
        beside.write_all(bytes)?;
        // A temporary file is private; the new one keeps the access of the old one. A
        // file system without permissions leaves it private, which loses nothing.
        let permissions = fs::metadata(&target)?.permissions();
        let _ = beside.as_file().set_permissions(permissions);
        beside.as_file().sync_all()?;
        beside.persist(&target).map_err(|error| error.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};

    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_new_file_is_written_whole() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("libro.pdf");
        Destination::chosen(path.clone()).publish(b"new").unwrap();
        assert_eq!(fs::read(path).unwrap(), b"new");
        assert_eq!(names(root.path()), ["libro.pdf"]);
    }

    #[test]
    fn a_file_that_appeared_after_the_choice_is_never_overwritten() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("libro.pdf");
        let destination = Destination::chosen(path.clone());
        fs::write(&path, b"someone else").unwrap();
        let error = destination.publish(b"new").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).unwrap(), b"someone else");
        assert_eq!(names(root.path()), ["libro.pdf"]);
    }

    #[test]
    fn a_file_the_author_agreed_to_replace_is_replaced_and_keeps_its_access() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("libro.pdf");
        fs::write(&path, b"old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        Destination::chosen(path.clone()).publish(b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
        assert_eq!(names(root.path()), ["libro.pdf"]);
    }

    #[test]
    fn a_file_that_went_away_after_the_choice_is_created() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("libro.pdf");
        fs::write(&path, b"old").unwrap();
        let destination = Destination::chosen(path.clone());
        fs::remove_file(&path).unwrap();
        destination.publish(b"new").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    #[test]
    fn only_a_file_that_is_new_is_taken_back() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("libro.pdf");
        let destination = Destination::chosen(path.clone());
        destination.publish(b"new").unwrap();
        destination.withdraw();
        assert!(!path.exists());
        fs::write(&path, b"old").unwrap();
        let destination = Destination::chosen(path.clone());
        destination.publish(b"new").unwrap();
        destination.withdraw();
        assert_eq!(fs::read(path).unwrap(), b"new");
    }

    #[test]
    fn a_link_stays_a_link() {
        let root = tempfile::tempdir().unwrap();
        let (real, link) = (root.path().join("vero.pdf"), root.path().join("libro.pdf"));
        fs::write(&real, b"old").unwrap();
        symlink(&real, &link).unwrap();
        Destination::chosen(link.clone()).publish(b"new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&real).unwrap(), b"new");
    }

    #[test]
    fn a_folder_that_is_gone_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("via/libro.pdf");
        let error = Destination::chosen(path).publish(b"new").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}
