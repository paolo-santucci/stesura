//! The parts of a Word document: which file of the archive is which.
//!
//! Nothing is unpacked to the disk, so the names in the archive name nothing outside
//! it. A part is read up to a size, whatever the archive says of it.

use super::super::ImportError;
use super::xml::for_each_child;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek};
use zip::result::ZipError;
use zip::ZipArchive;

/// The most bytes read of one part. The text of the longest novels takes a tenth.
const LARGEST_PART: u64 = 128 << 20;
/// What a file made by Word 2003 starts with, and any document with a password.
const OLD_OFFICE: [u8; 4] = [0xD0, 0xCF, 0x11, 0xE0];

pub(super) struct Package {
    archive: ZipArchive<File>,
    /// The name of the main part.
    main: String,
    /// The parts the main one refers to, by the last word of their type.
    related: HashMap<String, String>,
}

/// The failure of a reader that stops at the limit of a part.
fn past_the_limit() -> io::Error {
    io::Error::other(PastTheLimit)
}

#[derive(Debug)]
struct PastTheLimit;

impl std::fmt::Display for PastTheLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the part is too large")
    }
}

impl std::error::Error for PastTheLimit {}

/// What a failure to read a part means.
pub(super) fn read_error(error: io::Error) -> ImportError {
    if error
        .get_ref()
        .is_some_and(|inner| inner.is::<PastTheLimit>())
    {
        return ImportError::TooLarge;
    }
    match error.kind() {
        // The archive and its compression report damage so.
        io::ErrorKind::InvalidData
        | io::ErrorKind::InvalidInput
        | io::ErrorKind::UnexpectedEof
        | io::ErrorKind::Other => ImportError::Damaged,
        _ => ImportError::Io(error),
    }
}

fn zip_error(error: ZipError) -> ImportError {
    match error {
        ZipError::Io(error) => read_error(error),
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => ImportError::Protected,
        _ => ImportError::Damaged,
    }
}

/// Reads up to the limit and then fails, so that a part that was cut is no part that
/// ended.
struct Limited<R> {
    inner: R,
    left: u64,
}

impl<R: Read> Read for Limited<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.inner.read(buffer)?;
        self.left = self
            .left
            .checked_sub(count as u64)
            .ok_or_else(past_the_limit)?;
        Ok(count)
    }
}

impl Package {
    /// Opens the archive and finds its main part.
    pub(super) fn open(mut file: File) -> Result<Self, ImportError> {
        let mut start = Vec::new();
        file.by_ref().take(4).read_to_end(&mut start)?;
        if start == OLD_OFFICE {
            return Err(if is_protected(&mut file)? {
                ImportError::Protected
            } else {
                ImportError::OldFormat
            });
        }
        file.rewind()?;
        let mut package = Self {
            archive: ZipArchive::new(file).map_err(zip_error)?,
            main: "word/document.xml".to_owned(),
            related: HashMap::new(),
        };
        let document = package
            .relations("_rels/.rels", "")?
            .remove("officeDocument");
        package.main = document.unwrap_or(package.main);
        let (folder, name) = package.main.rsplit_once('/').unwrap_or(("", &package.main));
        let folder = folder.to_owned();
        let relations = joined(&folder, &format!("_rels/{name}.rels"));
        package.related = package.relations(&relations, &folder)?;
        Ok(package)
    }

    /// The parts named in the part `name`, with paths from `folder`; none when it is not
    /// there. A target outside the archive is left out.
    fn relations(
        &mut self,
        name: &str,
        folder: &str,
    ) -> Result<HashMap<String, String>, ImportError> {
        let mut found = HashMap::new();
        let Some(part) = self.part(name)? else {
            return Ok(found);
        };
        for_each_child(part, None, |relation| {
            let is_outside = relation.attribute("TargetMode") == Some("External");
            let kind = relation
                .attribute("Type")
                .and_then(|kind| kind.rsplit('/').next());
            if let (Some(kind), Some(target), false) =
                (kind, relation.attribute("Target"), is_outside)
            {
                found
                    .entry(kind.to_owned())
                    .or_insert_with(|| joined(folder, target));
            }
            Ok(())
        })?;
        Ok(found)
    }

    /// The part `name`, to read; `None` when the archive has none.
    fn part(&mut self, name: &str) -> Result<Option<impl BufRead + '_>, ImportError> {
        match self.archive.by_name(name) {
            Ok(file) => Ok(Some(BufReader::new(Limited {
                inner: file,
                left: LARGEST_PART,
            }))),
            Err(ZipError::FileNotFound) => Ok(None),
            Err(error) => Err(zip_error(error)),
        }
    }

    /// The part with the text of the document.
    pub(super) fn main(&mut self) -> Result<impl BufRead + '_, ImportError> {
        let name = self.main.clone();
        self.part(&name)?.ok_or(ImportError::Damaged)
    }

    /// The part of the type `kind`, such as `styles`.
    pub(super) fn related(&mut self, kind: &str) -> Result<Option<impl BufRead + '_>, ImportError> {
        let name = self.related.get(kind).cloned();
        self.part(name.as_deref().unwrap_or_default())
    }

    /// The properties of the document: its author among them.
    pub(super) fn properties(&mut self) -> Result<Option<impl BufRead + '_>, ImportError> {
        self.part("docProps/core.xml")
    }
}

/// Whether a file in the container of the old Office is a new document behind a
/// password: the directory of the container names the part that holds it.
fn is_protected(file: &mut File) -> io::Result<bool> {
    /// Word writes the directory near the start or the end; the whole of a common file
    /// is searched.
    const SEARCHED: u64 = 64 << 20;
    /// Every entry of the directory takes this many bytes and starts with its name.
    const ENTRY: usize = 128;
    let name = "EncryptedPackage".encode_utf16();
    let name: Vec<u8> = name.flat_map(u16::to_le_bytes).collect();
    let mut bytes = Vec::new();
    file.rewind()?;
    file.take(SEARCHED).read_to_end(&mut bytes)?;
    Ok(bytes.chunks(ENTRY).any(|entry| entry.starts_with(&name)))
}

/// `target` from `folder`, as a name of the archive. One that leads out of the archive
/// is a name it does not have.
fn joined(folder: &str, target: &str) -> String {
    let from = if target.starts_with('/') { "" } else { folder };
    let mut parts: Vec<&str> = Vec::new();
    for part in from.split('/').chain(target.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_inside_the_archive() {
        assert_eq!(joined("word", "styles.xml"), "word/styles.xml");
        assert_eq!(joined("word", "/word/styles.xml"), "word/styles.xml");
        assert_eq!(joined("word", "../a/./b.xml"), "a/b.xml");
        assert_eq!(joined("word", "../../../etc/passwd"), "etc/passwd");
    }

    #[test]
    fn a_part_that_goes_on_past_the_limit_is_an_error_and_not_an_end() {
        let mut limited = Limited {
            inner: io::repeat(b' '),
            left: 10_000,
        };
        let error = io::copy(&mut limited, &mut io::sink()).unwrap_err();
        assert!(matches!(read_error(error), ImportError::TooLarge));
    }
}
