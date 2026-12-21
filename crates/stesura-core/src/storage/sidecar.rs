//! Wire format of the three sidecar index files (spec §5.2.5): `annotations.toml`,
//! `notes/index.toml` and `darlings/index.toml`.
//!
//! This module owns only the TOML text. It maps each file to plain entries that
//! carry stable identifiers as [`Uuid`]s, the same convention `book_file` uses;
//! the loader maps entries to document records and reads the Markdown body of
//! each *listed* note or Darling. A body file that no entry lists is never
//! opened here or by the loader.
//!
//! Every file starts with `schema_version = 2`. The version is probed on its
//! own before the strict parse, so a file of another version is reported as
//! unsupported even when it holds fields this build does not know. An empty
//! file, text that is not TOML, a missing or negative version, an unknown
//! field, a malformed UUID, an unknown `target.kind` and a duplicate record id
//! are all `InvalidSidecar`. A file with zero records is valid. Errors never
//! carry the file's text or a path: the parser's messages quote the source and
//! are dropped.

use super::manifest::SCHEMA_VERSION;
use crate::{Error, Result};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

/// One placeholder record of `annotations.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlaceholderEntry {
    pub(crate) id: Uuid,
    pub(crate) text: String,
    pub(crate) resolved: bool,
}

/// What a note of `notes/index.toml` is attached to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum NoteTargetEntry {
    // Struct-like so `deny_unknown_fields` rejects a stray `id` on a book note.
    Book {},
    Chapter { id: Uuid },
    Anchor { id: Uuid },
}

/// One note of `notes/index.toml`. The body lives in `notes/<id>.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NoteEntry {
    pub(crate) id: Uuid,
    pub(crate) target: NoteTargetEntry,
}

/// Where a Darling was set aside from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DarlingOriginEntry {
    pub(crate) chapter: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) anchor: Option<Uuid>,
}

/// One Darling of `darlings/index.toml`. The body lives in `darlings/<id>.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DarlingEntry {
    pub(crate) id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) origin: Option<DarlingOriginEntry>,
}

/// Reads `schema_version` alone, ignoring every other field, so a file of
/// another format version is told apart from a corrupt one.
#[derive(Deserialize)]
struct VersionProbe {
    schema_version: i64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct AnnotationsFile {
    schema_version: u32,
    #[serde(default)]
    placeholders: Vec<PlaceholderEntry>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct NotesIndexFile {
    schema_version: u32,
    #[serde(default)]
    notes: Vec<NoteEntry>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DarlingsIndexFile {
    schema_version: u32,
    #[serde(default)]
    darlings: Vec<DarlingEntry>,
}

/// Checks the format version of a sidecar, then parses it strictly.
///
/// # Errors
///
/// `UnsupportedVersion` for a non-negative integer version other than the
/// supported one; `InvalidSidecar` for empty or non-TOML text, a missing,
/// negative or non-integer version, and any strict-schema mismatch.
fn parse_versioned<T: DeserializeOwned>(source: &str) -> Result<T> {
    let probe: VersionProbe = toml::from_str(source).map_err(|_| Error::InvalidSidecar)?;
    if probe.schema_version < 0 {
        return Err(Error::InvalidSidecar);
    }
    if probe.schema_version != i64::from(SCHEMA_VERSION) {
        return Err(Error::UnsupportedVersion);
    }
    toml::from_str(source).map_err(|_| Error::InvalidSidecar)
}

/// Fails with `InvalidSidecar` when a record identifier occurs twice.
fn require_unique(ids: impl Iterator<Item = Uuid>) -> Result<()> {
    // Each identifier must be new to the set; the first repeat ends the walk.
    let mut seen = HashSet::new();
    if ids.into_iter().all(|id| seen.insert(id)) {
        Ok(())
    } else {
        Err(Error::InvalidSidecar)
    }
}

/// Parses the text of `annotations.toml`.
///
/// # Errors
///
/// `UnsupportedVersion` or `InvalidSidecar` as for [`parse_versioned`], and
/// `InvalidSidecar` for a duplicate placeholder id.
pub(crate) fn parse_annotations(source: &str) -> Result<Vec<PlaceholderEntry>> {
    let file: AnnotationsFile = parse_versioned(source)?;
    require_unique(file.placeholders.iter().map(|entry| entry.id))?;
    Ok(file.placeholders)
}

/// Renders `annotations.toml`, refusing duplicate ids so the file read back
/// is always valid.
///
/// # Errors
///
/// `InvalidSidecar` for a duplicate id; `Serialization` if TOML output fails.
pub(crate) fn serialize_annotations(entries: &[PlaceholderEntry]) -> Result<String> {
    require_unique(entries.iter().map(|entry| entry.id))?;
    let file = AnnotationsFile {
        schema_version: SCHEMA_VERSION,
        placeholders: entries.to_vec(),
    };
    toml::to_string(&file).map_err(|_| Error::Serialization)
}

/// Parses the text of `notes/index.toml`.
///
/// # Errors
///
/// `UnsupportedVersion` or `InvalidSidecar` as for [`parse_versioned`], and
/// `InvalidSidecar` for a duplicate note id or an unknown `target.kind`.
pub(crate) fn parse_notes_index(source: &str) -> Result<Vec<NoteEntry>> {
    let file: NotesIndexFile = parse_versioned(source)?;
    require_unique(file.notes.iter().map(|entry| entry.id))?;
    Ok(file.notes)
}

/// Renders `notes/index.toml`, refusing duplicate ids.
///
/// # Errors
///
/// `InvalidSidecar` for a duplicate id; `Serialization` if TOML output fails.
pub(crate) fn serialize_notes_index(entries: &[NoteEntry]) -> Result<String> {
    require_unique(entries.iter().map(|entry| entry.id))?;
    let file = NotesIndexFile {
        schema_version: SCHEMA_VERSION,
        notes: entries.to_vec(),
    };
    toml::to_string(&file).map_err(|_| Error::Serialization)
}

/// Parses the text of `darlings/index.toml`.
///
/// # Errors
///
/// `UnsupportedVersion` or `InvalidSidecar` as for [`parse_versioned`], and
/// `InvalidSidecar` for a duplicate Darling id.
pub(crate) fn parse_darlings_index(source: &str) -> Result<Vec<DarlingEntry>> {
    let file: DarlingsIndexFile = parse_versioned(source)?;
    require_unique(file.darlings.iter().map(|entry| entry.id))?;
    Ok(file.darlings)
}

/// Renders `darlings/index.toml`, refusing duplicate ids.
///
/// # Errors
///
/// `InvalidSidecar` for a duplicate id; `Serialization` if TOML output fails.
pub(crate) fn serialize_darlings_index(entries: &[DarlingEntry]) -> Result<String> {
    require_unique(entries.iter().map(|entry| entry.id))?;
    let file = DarlingsIndexFile {
        schema_version: SCHEMA_VERSION,
        darlings: entries.to_vec(),
    };
    toml::to_string(&file).map_err(|_| Error::Serialization)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::book_file::BookFile;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn id() -> Uuid {
        Uuid::new_v4()
    }

    fn placeholders() -> Vec<PlaceholderEntry> {
        vec![
            PlaceholderEntry {
                id: id(),
                text: "a\tb \u{e8}\u{1F600} \"q\" \\".into(),
                resolved: true,
            },
            PlaceholderEntry {
                id: id(),
                text: String::new(),
                resolved: false,
            },
        ]
    }

    fn notes() -> Vec<NoteEntry> {
        vec![
            NoteEntry {
                id: id(),
                target: NoteTargetEntry::Book {},
            },
            NoteEntry {
                id: id(),
                target: NoteTargetEntry::Chapter { id: id() },
            },
            NoteEntry {
                id: id(),
                target: NoteTargetEntry::Anchor { id: id() },
            },
        ]
    }

    fn darlings() -> Vec<DarlingEntry> {
        let origin = DarlingOriginEntry {
            chapter: id(),
            anchor: None,
        };
        vec![
            DarlingEntry {
                id: id(),
                origin: None,
            },
            DarlingEntry {
                id: id(),
                origin: Some(origin),
            },
            DarlingEntry {
                id: id(),
                origin: Some(DarlingOriginEntry {
                    anchor: Some(id()),
                    ..origin
                }),
            },
        ]
    }

    #[test]
    fn each_schema_round_trips_its_records() {
        let p = placeholders();
        assert_eq!(
            parse_annotations(&serialize_annotations(&p).unwrap()).unwrap(),
            p
        );
        let n = notes();
        assert_eq!(
            parse_notes_index(&serialize_notes_index(&n).unwrap()).unwrap(),
            n
        );
        let d = darlings();
        assert_eq!(
            parse_darlings_index(&serialize_darlings_index(&d).unwrap()).unwrap(),
            d
        );
    }

    #[test]
    fn serialised_files_start_with_version_two() {
        assert!(serialize_annotations(&placeholders())
            .unwrap()
            .contains("schema_version = 2"));
        assert!(serialize_notes_index(&notes())
            .unwrap()
            .contains("schema_version = 2"));
        assert!(serialize_darlings_index(&darlings())
            .unwrap()
            .contains("schema_version = 2"));
    }

    #[test]
    fn empty_lists_are_valid_and_a_bare_version_is_an_empty_list() {
        assert!(parse_annotations(&serialize_annotations(&[]).unwrap())
            .unwrap()
            .is_empty());
        assert!(parse_notes_index("schema_version = 2\n")
            .unwrap()
            .is_empty());
        assert!(parse_darlings_index("schema_version = 2\n")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn other_versions_are_unsupported_even_with_unknown_fields() {
        let source = "schema_version = 3\nfuture = \"x\"\n[[placeholders]]\nwhat = 1\n";
        assert!(matches!(
            parse_annotations(source),
            Err(Error::UnsupportedVersion)
        ));
        assert!(matches!(
            parse_notes_index(source),
            Err(Error::UnsupportedVersion)
        ));
        assert!(matches!(
            parse_darlings_index(source),
            Err(Error::UnsupportedVersion)
        ));
        let v1 = "schema_version = 1\n";
        assert!(matches!(
            parse_notes_index(v1),
            Err(Error::UnsupportedVersion)
        ));
    }

    #[test]
    fn untrustworthy_text_is_invalid_sidecar() {
        let a = id();
        let dup = format!(
            "schema_version = 2\n[[notes]]\nid = \"{a}\"\ntarget = {{ kind = \"book\" }}\n\
             [[notes]]\nid = \"{a}\"\ntarget = {{ kind = \"book\" }}\n"
        );
        let bad_uuid =
            "schema_version = 2\n[[notes]]\nid = \"not-a-uuid\"\ntarget = { kind = \"book\" }\n";
        let bad_kind =
            format!("schema_version = 2\n[[notes]]\nid = \"{a}\"\ntarget = {{ kind = \"x\" }}\n");
        let book_with_id = format!(
            "schema_version = 2\n[[notes]]\nid = \"{a}\"\ntarget = {{ kind = \"book\", id = \"{a}\" }}\n"
        );
        let chapter_without_id = format!(
            "schema_version = 2\n[[notes]]\nid = \"{a}\"\ntarget = {{ kind = \"chapter\" }}\n"
        );
        let unknown_field = "schema_version = 2\nextra = true\n";
        for source in [
            "",
            "   \n",
            "not = [toml",
            "schema_version = -1\n",
            "schema_version = \"2\"\n",
            "notes = []\n",
            unknown_field,
            &dup,
            bad_uuid,
            &bad_kind,
            &book_with_id,
            &chapter_without_id,
        ] {
            let error = parse_notes_index(source).unwrap_err();
            assert!(
                matches!(error, Error::InvalidSidecar),
                "{source:?} gave {error:?}"
            );
        }
    }

    #[test]
    fn duplicate_ids_in_every_schema_are_invalid_sidecar() {
        let p = PlaceholderEntry {
            id: id(),
            text: "x".into(),
            resolved: false,
        };
        let d = DarlingEntry {
            id: id(),
            origin: None,
        };
        let twice_p = format!(
            "schema_version = 2\n[[placeholders]]\nid = \"{0}\"\ntext = \"x\"\nresolved = false\n\
             [[placeholders]]\nid = \"{0}\"\ntext = \"y\"\nresolved = true\n",
            p.id
        );
        assert!(matches!(
            parse_annotations(&twice_p),
            Err(Error::InvalidSidecar)
        ));

        assert!(matches!(
            serialize_annotations(&[p.clone(), p]),
            Err(Error::InvalidSidecar)
        ));
        assert!(matches!(
            serialize_darlings_index(&[d, d]),
            Err(Error::InvalidSidecar)
        ));
        let n = NoteEntry {
            id: id(),
            target: NoteTargetEntry::Book {},
        };
        assert!(matches!(
            serialize_notes_index(&[n, n]),
            Err(Error::InvalidSidecar)
        ));
    }

    #[test]
    fn malformed_darling_origin_is_invalid_sidecar() {
        let a = id();
        for origin in [
            "{ anchor = \"%s\" }",
            "{ chapter = \"nope\" }",
            "{ chapter = \"%s\", extra = 1 }",
        ] {
            let origin = origin.replace("%s", &a.to_string());
            let source =
                format!("schema_version = 2\n[[darlings]]\nid = \"{a}\"\norigin = {origin}\n");
            assert!(
                matches!(parse_darlings_index(&source), Err(Error::InvalidSidecar)),
                "{origin}"
            );
        }
    }

    #[test]
    fn errors_carry_no_path_or_source_text() {
        let secret = "/home/author/secret-manuscript";
        let source = format!("schema_version = 2\nunknown = \"{secret}\"\n");
        for error in [
            parse_annotations(&source).unwrap_err(),
            parse_notes_index(&source).unwrap_err(),
            parse_darlings_index(&source).unwrap_err(),
            parse_notes_index(&format!("schema_version = 3\nx = \"{secret}\"\n")).unwrap_err(),
        ] {
            assert!(!format!("{error} {error:?}").contains(secret));
        }
    }

    #[test]
    fn symlinked_and_zero_byte_index_files_are_invalid_sidecar() {
        let dir = tempfile::tempdir().unwrap();
        let book = dir.path();
        fs::create_dir(book.join("notes")).unwrap();
        let outside = book.join("outside.toml");
        fs::write(&outside, "schema_version = 2\n").unwrap();
        symlink(&outside, book.join("notes/index.toml")).unwrap();
        let symlinked = BookFile::NotesIndex.read_text(book);
        assert!(matches!(symlinked, Err(Error::InvalidSidecar)));

        fs::write(book.join("annotations.toml"), "").unwrap();
        let text = BookFile::Annotations.read_text(book).unwrap().unwrap();
        assert!(matches!(
            parse_annotations(&text),
            Err(Error::InvalidSidecar)
        ));
    }
}
