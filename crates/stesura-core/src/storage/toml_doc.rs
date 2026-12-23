//! The single schema version gate for the TOML files of a book, and the
//! unknown-key counter that backs the "unknown keys are kept" rule.
//!
//! Files are parsed into a [`DocumentMut`] so that a rewrite edits the text
//! that was read: keys this build does not know, comments and the order of
//! entries survive. Typed values are read separately by the caller.

use crate::{Error, Result};
use toml_edit::{DocumentMut, TableLike};

/// Parses `source` and checks its `schema_version` before any other field is
/// read, so a file of another format version is reported as unsupported even
/// when its other fields are unknown to this build.
///
/// `invalid` is the error of the caller's file kind, returned for text that is
/// not TOML (a duplicated key included) and for a missing, negative or
/// non-integer version. The parser's messages quote the file and are dropped.
///
/// # Errors
///
/// [`Error::UnsupportedVersion`] for a non-negative integer version other than
/// `supported`; `invalid` as described above.
pub(super) fn parse_versioned(source: &str, supported: u32, invalid: Error) -> Result<DocumentMut> {
    let Ok(document) = source.parse::<DocumentMut>() else {
        return Err(invalid);
    };
    let Some(version) = document
        .get("schema_version")
        .and_then(|item| item.as_integer())
    else {
        return Err(invalid);
    };
    if version < 0 {
        return Err(invalid);
    }
    if version != i64::from(supported) {
        return Err(Error::UnsupportedVersion);
    }
    Ok(document)
}

/// Counts the keys of `table` that are not in `known`. Only the number is
/// reported: key names and values may be an author's words (NFR-09).
pub(super) fn unknown_key_count(table: &dyn TableLike, known: &[&str]) -> usize {
    table.iter().filter(|(key, _)| !known.contains(key)).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;

    fn gate(source: &str) -> Result<()> {
        parse_versioned(source, 2, Error::InvalidBook).map(|_| ())
    }

    #[test]
    fn version_gate_table() {
        assert!(gate("schema_version = 2\n").is_ok());
        assert!(gate("schema_version = 2\nunknown = true\n").is_ok());
        for source in [
            "schema_version = 1\n",
            "schema_version = 3\n",
            "schema_version = 0\n",
        ] {
            assert!(
                matches!(gate(source), Err(Error::UnsupportedVersion)),
                "{source}"
            );
        }
        for source in [
            "",
            "other = 2\n",
            "schema_version = -1\n",
            "schema_version = \"2\"\n",
            "schema_version = 2.0\n",
            "schema_version = true\n",
            "schema_version = 2\nschema_version = 2\n",
            "not toml [",
        ] {
            assert!(matches!(gate(source), Err(Error::InvalidBook)), "{source}");
        }
    }

    #[test]
    fn the_caller_chooses_the_error_for_malformed_input() {
        let result = parse_versioned("not toml [", 2, Error::CorruptJournal);
        assert!(matches!(result, Err(Error::CorruptJournal)));
    }

    #[test]
    fn unknown_keys_are_counted_against_the_known_list() {
        let doc: toml_edit::DocumentMut = "a = 1\nb = 2\nc = 3\n".parse().unwrap();
        assert_eq!(unknown_key_count(doc.as_table(), &["a"]), 2);
        assert_eq!(unknown_key_count(doc.as_table(), &["a", "b", "c"]), 0);
    }
}
