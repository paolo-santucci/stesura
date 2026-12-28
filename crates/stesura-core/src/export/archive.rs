//! A ZIP file made in memory, the container of EPUB and DOCX.

use super::process::ExportError;
use std::io::{self, Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

/// An archive that is being written. Its entries carry no date, so the same text
/// gives the same bytes but for the date inside the book.
pub(super) struct Archive(ZipWriter<Cursor<Vec<u8>>>);

impl Archive {
    pub(super) fn new() -> Self {
        Self(ZipWriter::new(Cursor::new(Vec::new())))
    }

    /// Adds the file `name`, compressed.
    ///
    /// # Errors
    /// [`ExportError::Working`] when the archive cannot hold it.
    pub(super) fn add(&mut self, name: &str, content: &[u8]) -> Result<(), ExportError> {
        self.put(name, content, CompressionMethod::Deflated)
    }

    /// Adds the file `name` as it is: a picture that is compressed already, or a
    /// name that programs look for at a fixed place in the archive.
    ///
    /// # Errors
    /// As [`Archive::add`].
    pub(super) fn store(&mut self, name: &str, content: &[u8]) -> Result<(), ExportError> {
        self.put(name, content, CompressionMethod::Stored)
    }

    fn put(
        &mut self,
        name: &str,
        content: &[u8],
        method: CompressionMethod,
    ) -> Result<(), ExportError> {
        let options = SimpleFileOptions::default()
            .compression_method(method)
            .last_modified_time(DateTime::default());
        self.0
            .start_file(name, options)
            .map_err(|error| ExportError::Working(io::Error::other(error)))?;
        self.0.write_all(content).map_err(ExportError::Working)
    }

    /// The bytes of the archive.
    ///
    /// # Errors
    /// As [`Archive::add`].
    pub(super) fn finish(self) -> Result<Vec<u8>, ExportError> {
        self.0
            .finish()
            .map(Cursor::into_inner)
            .map_err(|error| ExportError::Working(io::Error::other(error)))
    }
}

/// The names and the texts of the files in the archive `bytes`.
#[cfg(test)]
pub(super) fn files(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut file = archive.by_index(index).unwrap();
            let mut content = Vec::new();
            file.read_to_end(&mut content).unwrap();
            (file.name().unwrap().into_owned(), content)
        })
        .collect()
}
