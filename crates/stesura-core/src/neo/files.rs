//! Reading a folder of NEO. Nothing here writes: the source is the author's own
//! library, which another application may have open.

use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The folder of a library or of a book of NEO.
#[derive(Clone, Debug)]
pub(super) struct Folder(PathBuf);

/// What was found under the name of a file.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Found<T> {
    Whole(T),
    /// The file is not there.
    Missing,
    /// The file is there and cannot be read: damaged, or kept in the cloud only.
    Unreadable,
}

impl<T> Found<T> {
    pub(super) fn whole(self) -> Option<T> {
        match self {
            Self::Whole(value) => Some(value),
            Self::Missing | Self::Unreadable => None,
        }
    }
}

/// Whether `name` is one a file or folder of NEO can have. The names come from
/// JSON files anyone can edit, so they never lead out of their folder.
pub(super) fn is_safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', '\0'])
        && name.len() <= 200
}

impl Folder {
    pub(super) fn new(path: &Path) -> Self {
        Self(path.to_path_buf())
    }

    /// The folder `name` inside this one; `None` when there is no such real folder.
    pub(super) fn child(&self, name: &str) -> Option<Self> {
        let path = self.0.join(name);
        let is_folder = fs::symlink_metadata(&path).is_ok_and(|entry| entry.is_dir());
        (is_safe_name(name) && is_folder).then_some(Self(path))
    }

    /// The names of the regular files, sorted; none when the folder is not there.
    ///
    /// # Errors
    /// The folder cannot be listed.
    pub(super) fn files(&self) -> io::Result<Vec<String>> {
        self.names(|kind| kind.is_file())
    }

    /// The names of the folders, sorted.
    ///
    /// # Errors
    /// The folder cannot be listed.
    pub(super) fn folders(&self) -> io::Result<Vec<String>> {
        self.names(|kind| kind.is_dir())
    }

    fn names(&self, wanted: impl Fn(fs::FileType) -> bool) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.0)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if is_safe_name(&name) && wanted(entry.file_type()?) {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }

    /// The bytes of the regular file `name`, never through a link.
    pub(super) fn bytes(&self, name: &str) -> Found<Vec<u8>> {
        if !is_safe_name(name) {
            return Found::Unreadable;
        }
        let path = self.0.join(name);
        match fs::symlink_metadata(&path) {
            Ok(entry) if entry.is_file() => fs::read(path).map_or(Found::Unreadable, Found::Whole),
            Ok(_) => Found::Unreadable,
            // iCloud leaves this in the place of a file it has not brought down.
            Err(_) if fs::symlink_metadata(self.0.join(format!(".{name}.icloud"))).is_ok() => {
                Found::Unreadable
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Found::Missing,
            Err(_) => Found::Unreadable,
        }
    }

    /// The text of the file `name`.
    pub(super) fn text(&self, name: &str) -> Found<String> {
        match self.bytes(name) {
            Found::Whole(bytes) => String::from_utf8(bytes).map_or(Found::Unreadable, Found::Whole),
            Found::Missing => Found::Missing,
            Found::Unreadable => Found::Unreadable,
        }
    }

    /// The JSON file `name`, or the spare copy that NEO itself falls back on: the one
    /// being written when it stopped, then the version before.
    pub(super) fn json(&self, name: &str) -> Found<Value> {
        let mut seen = false;
        for name in [
            name.to_owned(),
            format!("{name}.tmp"),
            format!("{name}.bak"),
        ] {
            match self.text(&name) {
                Found::Whole(text) => match serde_json::from_str(&text) {
                    Ok(value) => return Found::Whole(value),
                    Err(_) => seen = true,
                },
                Found::Unreadable => seen = true,
                Found::Missing => {}
            }
        }
        if seen {
            Found::Unreadable
        } else {
            Found::Missing
        }
    }
}

/// The string under `key`, without the space around it; `None` when it is empty,
/// missing or not a string.
pub(super) fn string<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    let text = value.get(key)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

/// The list under `key`; empty when it is missing or not a list.
pub(super) fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    let found = value.get(key).and_then(Value::as_array);
    found.map_or(&[], Vec::as_slice)
}

/// The strings of the list under `key`.
pub(super) fn strings<'a>(value: &'a Value, key: &str) -> Vec<&'a str> {
    list(value, key).iter().filter_map(Value::as_str).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_file_gives_the_spare_copy_and_a_link_gives_nothing() {
        let root = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| fs::write(root.path().join(name), text).unwrap();
        let folder = Folder::new(root.path());
        write("a.json", "{\"title\": \"Il po");
        write("a.json.bak", "{\"title\": \"Il ponte\"}");
        write("b.json", "{");
        write(".c.json.icloud", "");
        std::os::unix::fs::symlink(root.path().join("a.json.bak"), root.path().join("d.json"))
            .unwrap();

        let a = folder.json("a.json").whole().unwrap();
        assert_eq!(string(&a, "title"), Some("Il ponte"));
        assert_eq!(folder.json("b.json"), Found::Unreadable);
        assert_eq!(folder.json("c.json"), Found::Unreadable);
        assert_eq!(folder.json("d.json"), Found::Unreadable);
        assert_eq!(folder.json("e.json"), Found::Missing);
        assert_eq!(folder.bytes("../a.json"), Found::Unreadable);
        assert_eq!(folder.files().unwrap(), ["a.json", "a.json.bak", "b.json"]);
    }
}
