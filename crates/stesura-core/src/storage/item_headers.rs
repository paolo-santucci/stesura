//! The TOML headers of the note, Darling and section files: which keys each
//! kind holds, how they are read and how they are written back (MR-15,
//! docs/FILE-FORMAT.md).
//!
//! | Kind | Keys |
//! |---|---|
//! | section | `schema_version` only: the identifier is the file name |
//! | note | `schema_version`, `order`, `target` (inline table: `kind` and, but for a book, `id`) |
//! | Darling | `schema_version`, `order`, optional `[origin]` (`chapter`, `section`, `before`, `after`) |
//!
//! A header that cannot be read is reported as an [`ItemDamage`] and the file is
//! left alone. A key this build does not know never damages a header: it is
//! counted, so the load report can say how many there are (FR-28), and it is
//! kept when the header is written back. Counts only: a key name may be an
//! author's word (NFR-09).

use super::book_file::parse_canonical_uuid;
use super::item_file;
use super::load_report::ItemDamage;
use super::manifest::SCHEMA_VERSION;
use super::toml_doc::{parse_versioned, unknown_key_count};
use crate::document::model::{AnchorId, SectionId};
use crate::document::{Darling, DarlingOrigin, Note, NoteTarget};
use crate::Error;
use toml_edit::{value, DocumentMut, InlineTable, Item, Table, TableLike};
use uuid::Uuid;

const SECTION_KEYS: [&str; 1] = ["schema_version"];
const NOTE_KEYS: [&str; 3] = ["schema_version", "order", "target"];
const TARGET_KEYS: [&str; 2] = ["kind", "id"];
const DARLING_KEYS: [&str; 3] = ["schema_version", "order", "origin"];
const ORIGIN_KEYS: [&str; 4] = ["chapter", "section", "before", "after"];

/// A header value and the number of keys it did not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parsed<T> {
    /// What the header says.
    pub(super) value: T,
    /// Keys of the header, nested tables included, that this build does not know.
    pub(super) unknown_keys: usize,
}

/// What a note header holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NoteHeader {
    /// Position in the list of notes.
    pub(super) order: i64,
    /// What the note is attached to.
    pub(super) target: NoteTarget,
}

/// What a Darling header holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DarlingHeader {
    /// Position in the list of Darlings.
    pub(super) order: i64,
    /// Where the passage came from, when the header says.
    pub(super) origin: Option<DarlingOrigin>,
}

/// Parses `header` as TOML and checks its version first, so a header of another
/// version is [`ItemDamage::UnsupportedVersion`] whatever else it holds. Text
/// that is not TOML, a duplicated key and a missing, negative or non-integer
/// version are [`ItemDamage::InvalidHeader`].
fn read_document(header: &str) -> Result<DocumentMut, ItemDamage> {
    parse_versioned(header, SCHEMA_VERSION, Error::InvalidBook).map_err(|error| match error {
        Error::UnsupportedVersion => ItemDamage::UnsupportedVersion,
        _ => ItemDamage::InvalidHeader,
    })
}

/// The integer `order` of a note or Darling header.
fn read_order(document: &DocumentMut) -> Result<i64, ItemDamage> {
    document
        .get("order")
        .and_then(Item::as_integer)
        .ok_or(ItemDamage::InvalidHeader)
}

/// The identifier under `key`: `None` when the key is absent, an error when it
/// is not a string in the lowercase hyphenated form the file names use.
fn read_id(table: &dyn TableLike, key: &str) -> Result<Option<Uuid>, ItemDamage> {
    let Some(item) = table.get(key) else {
        return Ok(None);
    };
    let text = item.as_str().ok_or(ItemDamage::InvalidHeader)?;
    let id = parse_canonical_uuid(text).ok_or(ItemDamage::InvalidHeader)?;
    Ok(Some(id))
}

/// The string under `key`, empty when the key is absent.
fn read_words(table: &dyn TableLike, key: &str) -> Result<String, ItemDamage> {
    let Some(item) = table.get(key) else {
        return Ok(String::new());
    };
    let words = item.as_str().ok_or(ItemDamage::InvalidHeader)?;
    Ok(words.to_owned())
}

/// Parses a section header and returns how many keys it did not know.
///
/// # Errors
///
/// [`ItemDamage::UnsupportedVersion`] or [`ItemDamage::InvalidHeader`] as for
/// every kind; an `id` key is also invalid, because the file name is the
/// identifier (FR-31).
pub(super) fn parse_section(header: &str) -> Result<usize, ItemDamage> {
    let document = read_document(header)?;
    if document.contains_key("id") {
        return Err(ItemDamage::InvalidHeader);
    }
    Ok(unknown_key_count(document.as_table(), &SECTION_KEYS))
}

/// Parses a note header.
///
/// # Errors
///
/// [`ItemDamage::UnsupportedVersion`] for another version;
/// [`ItemDamage::InvalidHeader`] for a missing or non-integer `order`, a missing
/// `target`, an unknown `kind`, a target that lacks the `id` its kind needs or
/// has one it does not, and an `id` that is not lowercase and hyphenated.
pub(super) fn parse_note(header: &str) -> Result<Parsed<NoteHeader>, ItemDamage> {
    let document = read_document(header)?;
    let order = read_order(&document)?;
    let target = document
        .get("target")
        .and_then(Item::as_table_like)
        .ok_or(ItemDamage::InvalidHeader)?;
    let kind = target
        .get("kind")
        .and_then(Item::as_str)
        .ok_or(ItemDamage::InvalidHeader)?;
    let id = read_id(target, "id")?;
    let parsed_target = match (kind, id) {
        ("book", None) => NoteTarget::Book,
        ("chapter", Some(id)) => NoteTarget::Chapter(id),
        ("section", Some(id)) => NoteTarget::Section(SectionId::from_uuid(id)),
        ("anchor", Some(id)) => NoteTarget::Anchor(AnchorId::from_uuid(id)),
        _ => return Err(ItemDamage::InvalidHeader),
    };
    let unknown_keys = unknown_key_count(document.as_table(), &NOTE_KEYS)
        + unknown_key_count(target, &TARGET_KEYS);
    Ok(Parsed {
        value: NoteHeader {
            order,
            target: parsed_target,
        },
        unknown_keys,
    })
}

/// Parses a Darling header.
///
/// # Errors
///
/// [`ItemDamage::UnsupportedVersion`] for another version;
/// [`ItemDamage::InvalidHeader`] for a missing or non-integer `order`, an
/// `origin` that is not a table or has no `chapter`, an identifier that is not
/// lowercase and hyphenated, and a `before` or `after` that is not a string.
pub(super) fn parse_darling(header: &str) -> Result<Parsed<DarlingHeader>, ItemDamage> {
    let document = read_document(header)?;
    let order = read_order(&document)?;
    let mut unknown_keys = unknown_key_count(document.as_table(), &DARLING_KEYS);
    let mut origin = None;
    if let Some(item) = document.get("origin") {
        let table = item.as_table_like().ok_or(ItemDamage::InvalidHeader)?;
        let chapter = read_id(table, "chapter")?.ok_or(ItemDamage::InvalidHeader)?;
        origin = Some(DarlingOrigin {
            chapter,
            section: read_id(table, "section")?.map(SectionId::from_uuid),
            before: read_words(table, "before")?,
            after: read_words(table, "after")?,
        });
        unknown_keys += unknown_key_count(table, &ORIGIN_KEYS);
    }
    Ok(Parsed {
        value: DarlingHeader { order, origin },
        unknown_keys,
    })
}

/// The header document to edit when a file is written: the one in `previous`
/// (the whole text of the file as it was read) when it still parses, so unknown
/// keys and comments survive, else an empty one.
fn base_document(previous: Option<&str>) -> DocumentMut {
    previous
        .and_then(|text| item_file::split(text).ok())
        .and_then(|parts| parts.header.parse::<DocumentMut>().ok())
        .unwrap_or_default()
}

/// Renders the header of a section file. The header holds `schema_version`
/// alone, because the file name is the identifier. `previous` is the text of
/// the file being replaced, if any; its unknown keys and comments are kept.
pub(super) fn render_section(previous: Option<&str>) -> String {
    let mut document = base_document(previous);
    document["schema_version"] = value(i64::from(SCHEMA_VERSION));
    document.to_string()
}

/// Renders the header of `note`. `previous` is the text of the file being
/// replaced, if any; its unknown keys and comments are kept.
pub(super) fn render_note(note: &Note, previous: Option<&str>) -> String {
    let mut document = base_document(previous);
    document["schema_version"] = value(i64::from(SCHEMA_VERSION));
    document["order"] = value(note.order);
    let (kind, id) = match note.target {
        NoteTarget::Book => ("book", None),
        NoteTarget::Chapter(id) => ("chapter", Some(id)),
        NoteTarget::Section(id) => ("section", Some(id.uuid())),
        NoteTarget::Anchor(id) => ("anchor", Some(id.uuid())),
    };
    if let Some(existing) = document.get_mut("target").and_then(Item::as_table_like_mut) {
        existing.remove("kind");
        existing.remove("id");
        fill_target(existing, kind, id);
    } else {
        let mut fresh = InlineTable::new();
        fill_target(&mut fresh, kind, id);
        fresh.fmt();
        document.insert("target", value(fresh));
    }
    document.to_string()
}

fn fill_target(table: &mut dyn TableLike, kind: &str, id: Option<Uuid>) {
    table.insert("kind", value(kind));
    if let Some(id) = id {
        table.insert("id", value(id.hyphenated().to_string()));
    }
}

/// Renders the header of `darling`, like [`render_note`].
pub(super) fn render_darling(darling: &Darling, previous: Option<&str>) -> String {
    let mut document = base_document(previous);
    document["schema_version"] = value(i64::from(SCHEMA_VERSION));
    document["order"] = value(darling.order);
    let Some(origin) = &darling.origin else {
        document.remove("origin");
        return document.to_string();
    };
    if let Some(existing) = document.get_mut("origin").and_then(Item::as_table_like_mut) {
        fill_origin(existing, origin);
    } else {
        let mut fresh = Table::new();
        fill_origin(&mut fresh, origin);
        document.insert("origin", Item::Table(fresh));
    }
    document.to_string()
}

/// Sets the four origin keys; an empty `before` or `after` and a missing
/// section are written as an absent key.
fn fill_origin(table: &mut dyn TableLike, origin: &DarlingOrigin) {
    table.insert("chapter", value(origin.chapter.hyphenated().to_string()));
    match origin.section {
        Some(section) => table.insert("section", value(section.uuid().hyphenated().to_string())),
        None => table.remove("section"),
    };
    for (key, words) in [("before", &origin.before), ("after", &origin.after)] {
        if words.is_empty() {
            table.remove(key);
        } else {
            table.insert(key, value(words.as_str()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECTION: Uuid = Uuid::from_u128(0x5ec7);
    const CHAPTER: Uuid = Uuid::from_u128(0xc4a7);

    fn header(extra: &str) -> String {
        format!("schema_version = 2\n{extra}")
    }

    #[test]
    fn section_header_accepts_the_version_alone_and_counts_other_keys() {
        assert_eq!(parse_section("schema_version = 2\n"), Ok(0));
        assert_eq!(parse_section(&header("tags = [\"a\"]\nmood = 1\n")), Ok(2));
    }

    #[test]
    fn section_header_never_repeats_the_identifier() {
        let source = header(&format!("id = \"{SECTION}\"\n"));
        assert_eq!(parse_section(&source), Err(ItemDamage::InvalidHeader));
    }

    #[test]
    fn version_failures_are_typed_for_every_kind() {
        // One result per kind of file, for the same header text.
        let outcomes = |text: &str| {
            [
                parse_section(text).map(drop),
                parse_note(text).map(drop),
                parse_darling(text).map(drop),
            ]
        };
        for outcome in outcomes("schema_version = 3\norder = 1\ntarget = { kind = \"book\" }\n") {
            assert_eq!(outcome, Err(ItemDamage::UnsupportedVersion));
        }
        for source in [
            "",
            "order = 1\n",
            "schema_version = -1\n",
            "schema_version = \"2\"\n",
            "schema_version = 2.0\n",
            "schema_version = 2\nschema_version = 2\n",
            "not toml [",
        ] {
            for outcome in outcomes(source) {
                assert_eq!(outcome, Err(ItemDamage::InvalidHeader), "{source:?}");
            }
        }
    }

    #[test]
    fn note_header_reads_every_target_kind() {
        let cases = [
            ("{ kind = \"book\" }", NoteTarget::Book),
            (
                &format!("{{ kind = \"chapter\", id = \"{CHAPTER}\" }}"),
                NoteTarget::Chapter(CHAPTER),
            ),
            (
                &format!("{{ kind = \"section\", id = \"{SECTION}\" }}"),
                NoteTarget::Section(SectionId::from_uuid(SECTION)),
            ),
            (
                &format!("{{ kind = \"anchor\", id = \"{SECTION}\" }}"),
                NoteTarget::Anchor(AnchorId::from_uuid(SECTION)),
            ),
        ];
        for (target, expected) in cases {
            let parsed = parse_note(&header(&format!("order = -3\ntarget = {target}\n"))).unwrap();
            assert_eq!(
                parsed.value,
                NoteHeader {
                    order: -3,
                    target: expected
                }
            );
            assert_eq!(parsed.unknown_keys, 0);
        }
    }

    #[test]
    fn note_header_accepts_a_target_written_as_a_table() {
        let source = header(&format!(
            "order = 1\n[target]\nkind = \"chapter\"\nid = \"{CHAPTER}\"\n"
        ));
        assert_eq!(
            parse_note(&source).unwrap().value.target,
            NoteTarget::Chapter(CHAPTER)
        );
    }

    #[test]
    fn note_header_failures_are_invalid_header() {
        let upper = CHAPTER.to_string().to_uppercase();
        let bad_targets = [
            "{ kind = \"folder\" }".to_owned(),
            "{ kind = \"chapter\" }".to_owned(),
            "{ kind = \"book\", id = \"x\" }".to_owned(),
            format!("{{ kind = \"book\", id = \"{CHAPTER}\" }}"),
            format!("{{ kind = \"chapter\", id = \"{upper}\" }}"),
            "{ kind = \"chapter\", id = \"not-a-uuid\" }".to_owned(),
            "{ id = \"x\" }".to_owned(),
            "\"book\"".to_owned(),
            "3".to_owned(),
        ];
        for target in bad_targets {
            let source = header(&format!("order = 1\ntarget = {target}\n"));
            assert_eq!(
                parse_note(&source),
                Err(ItemDamage::InvalidHeader),
                "{target}"
            );
        }
        for source in [
            header("order = \"1\"\ntarget = { kind = \"book\" }\n"),
            header("order = 1.5\ntarget = { kind = \"book\" }\n"),
            header("target = { kind = \"book\" }\n"),
            header("order = 1\n"),
        ] {
            assert_eq!(
                parse_note(&source),
                Err(ItemDamage::InvalidHeader),
                "{source:?}"
            );
        }
    }

    #[test]
    fn note_header_counts_unknown_keys_at_both_levels() {
        let source =
            header("order = 1\nextra = true\ntarget = { kind = \"book\", note = \"x\" }\n");
        assert_eq!(parse_note(&source).unwrap().unknown_keys, 2);
    }

    #[test]
    fn darling_header_reads_the_optional_origin() {
        let bare = parse_darling(&header("order = 4\n")).unwrap();
        assert_eq!(
            bare.value,
            DarlingHeader {
                order: 4,
                origin: None
            }
        );
        let source = header(&format!(
            "order = 4\n[origin]\nchapter = \"{CHAPTER}\"\nsection = \"{SECTION}\"\nbefore = \"a \\\"b\\\"\"\nafter = \"è\"\n"
        ));
        let full = parse_darling(&source).unwrap();
        assert_eq!(
            full.value.origin,
            Some(DarlingOrigin {
                chapter: CHAPTER,
                section: Some(SectionId::from_uuid(SECTION)),
                before: "a \"b\"".to_owned(),
                after: "è".to_owned(),
            })
        );
        let minimal = parse_darling(&header(&format!(
            "order = 0\n[origin]\nchapter = \"{CHAPTER}\"\n"
        )))
        .unwrap();
        let origin = minimal.value.origin.unwrap();
        assert_eq!(
            (
                origin.section,
                origin.before.as_str(),
                origin.after.as_str()
            ),
            (None, "", "")
        );
    }

    #[test]
    fn darling_header_failures_are_invalid_header() {
        for extra in [
            "order = 1\norigin = 3\n".to_owned(),
            "order = 1\n[origin]\nsection = \"x\"\n".to_owned(),
            format!(
                "order = 1\n[origin]\nchapter = \"{}\"\n",
                CHAPTER.to_string().to_uppercase()
            ),
            format!("order = 1\n[origin]\nchapter = \"{CHAPTER}\"\nbefore = 5\n"),
            format!("order = 1\n[origin]\nchapter = \"{CHAPTER}\"\nsection = \"nope\"\n"),
            "[origin]\nchapter = \"x\"\n".to_owned(),
        ] {
            assert_eq!(
                parse_darling(&header(&extra)),
                Err(ItemDamage::InvalidHeader),
                "{extra:?}"
            );
        }
    }

    fn note(order: i64, target: NoteTarget) -> Note {
        use crate::document::model::NoteId;
        Note {
            id: NoteId::from_uuid(Uuid::from_u128(1)),
            target,
            order,
            body: crate::markdown::parse_item_body(""),
        }
    }

    #[test]
    fn rendered_note_headers_read_back() {
        for target in [
            NoteTarget::Book,
            NoteTarget::Chapter(CHAPTER),
            NoteTarget::Section(SectionId::from_uuid(SECTION)),
            NoteTarget::Anchor(AnchorId::from_uuid(SECTION)),
        ] {
            let text = render_note(&note(7, target), None);
            let parsed = parse_note(&text).unwrap();
            assert_eq!(parsed.value, NoteHeader { order: 7, target });
            assert_eq!(parsed.unknown_keys, 0);
        }
    }

    #[test]
    fn rewriting_a_header_keeps_the_keys_it_does_not_know() {
        let previous = "+++\nschema_version = 2\n# mine\nmood = \"calm\"\norder = 1\ntarget = { kind = \"book\" }\n+++\n\nbody\n";
        let text = render_note(&note(9, NoteTarget::Chapter(CHAPTER)), Some(previous));
        assert!(text.contains("# mine"), "{text}");
        assert!(text.contains("mood = \"calm\""), "{text}");
        let parsed = parse_note(&text).unwrap();
        assert_eq!(parsed.unknown_keys, 1);
        assert_eq!(
            parsed.value,
            NoteHeader {
                order: 9,
                target: NoteTarget::Chapter(CHAPTER)
            }
        );
    }

    #[test]
    fn rendered_darling_headers_read_back_with_escaped_words() {
        use crate::document::model::DarlingId;
        let origin = DarlingOrigin {
            chapter: CHAPTER,
            section: Some(SectionId::from_uuid(SECTION)),
            before: "line \"one\"\nline two \\".to_owned(),
            after: String::new(),
        };
        for origin in [None, Some(origin)] {
            let darling = Darling {
                id: DarlingId::from_uuid(Uuid::from_u128(2)),
                origin: origin.clone(),
                order: 2,
                body: crate::markdown::parse_item_body(""),
            };
            let text = render_darling(&darling, None);
            assert_eq!(
                parse_darling(&text).unwrap().value,
                DarlingHeader { order: 2, origin }
            );
        }
    }
}
